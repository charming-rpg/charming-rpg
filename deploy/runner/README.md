# The runner for the page's tests

The page's tests (`scripts/test-web.sh`) run four stacks side by side, each a
server, Dex and PostgreSQL in Docker, and drive them with Chromium. GitHub's
own runners have four cores: there, some tests lose their connection
("socket hang up") or measure a different layout, though every one passes on
a developer's machine. So the page job in `.github/workflows/ci.yml` runs on
a machine of a maintainer's, a self-hosted runner labelled `charming-page`.
The tests job, every group of `scripts/test.sh`, which took half an hour on
GitHub's runners, runs there too, in a container of its own labelled
`charming-tests`, made by the same script. It keeps its build in the
container's memory, pruned after each run, so a run builds only what changed
and the disk is not written to (see Keeping a build in memory):

```
RUNNER_CONTAINER=charming-tests RUNNER_LABELS=charming-tests RUNNER_CPUS=10 \
RUNNER_MEMORY=48GiB RUNNER_BUILD_MEMORY=24G deploy/runner/make-runner.sh
```

The repository is public, so anyone may open a pull request, and a pull
request can change the workflow. Two things keep such a change off the
machine:

* GitHub runs no workflow of an outside contributor's pull request until a
  maintainer approves it (Settings, Actions, General: "Require approval for
  all external contributors"). Approve one only after reading what it
  changes, `.github/` and every script it runs above all
* the runner is an unprivileged LXD container, with its own Docker inside: a
  job sees nothing of the host's files, keys, Docker or other containers

## Making it

On the host, as a user in the `lxd` group, with `gh` signed in as an
administrator of the repository:

1. Set up LXD once, with a bridge and a storage pool, e.g.
   `lxd init --auto --storage-backend dir --storage-pool ...`, or a preseed
2. Where Docker runs on the host too, its firewall drops the bridge's traffic.
   `lxdbr0-docker.service` lets it through, each time Docker starts:

   ```
   sudo install -m644 deploy/runner/lxdbr0-docker.service /etc/systemd/system/
   sudo systemctl daemon-reload
   sudo systemctl enable --now lxdbr0-docker.service
   ```

3. `deploy/runner/make-runner.sh` makes the container, `charming-runner`, puts
   Docker and the runner in it, and registers the runner with the repository.
   Running it again updates the runner and registers it again. It puts the
   actions the workflows pin in the runner's archive cache, fetched with git:
   the runner downloads them from codeload.github.com, which can be slow
   enough that a download times out and the job never starts. So run it
   again after a change to the pins

The container keeps Docker's build cache and Playwright's Chromium between
runs, so a run after the first builds only what changed. The cache is kept to
20 GB, or `RUNNER_DOCKER_CACHE`, the oldest going first: Docker's own limit is
a share of the disk, and on a large one it had grown to 59 GB in nine days.
Changing the limit restarts Docker in the container, so do it while no job
runs. While the machine
is off, the page job waits for it, for up to a day.

## A runner for a game system published apart

A game system in a repository of its own, such as [the fifth edition game](https://github.com/charming-rpg/charming-rpg-system-fifth), runs its checks and tests on a container of its own, made by the same script, so its jobs and Charming's page job never share a machine's Docker:

```
RUNNER_CONTAINER=fifth-runner RUNNER_REPO=charming-rpg/charming-rpg-system-fifth \
RUNNER_LABELS=fifth-ci RUNNER_WORKFLOWS=../charming-rpg-system-fifth/.github/workflows \
RUNNER_CPUS=8 RUNNER_MEMORY=24GiB deploy/runner/make-runner.sh
```

Its repository must require approval for every outside contributor's workflow first, as Charming's does. `RUNNER_WORKFLOWS` names its workflows, whose pinned actions go in the runner's archive cache. Its workflow's `runs-on` names the label, `[self-hosted, fifth-ci]`, and installs rustup where the container has none.

## Keeping a build in memory

Each change to the engine builds nearly every test program again, about 10 GB, and an SSD wears by what is written to it. `RUNNER_BUILD_MEMORY`, e.g. `24G`, sets aside that much of the container's memory (`RUNNER_MEMORY`, which must leave room for the job as well) at `/home/runner/target-memory`, a tmpfs, and the tests job builds there. `scripts/ci-target.sh` chooses, before each run: the build is kept while there is room for what a run adds (12 GB), then its own crates are built again, and it is on the container's disk, in `~/target`, where no memory is set aside or it has no room. The size is fixed, so a build cannot take the memory of the rest of the job: one which outgrew it would fail, saying "No space left on device". A restart of the container empties it, and the next run builds everything, which takes a few minutes more.

Running the script again with another size changes it, and keeps the build. To take it away:

```
lxc exec charming-tests -- systemctl disable --now 'home-runner-target\x2dmemory.mount'
```

## Sharing the processor

`RUNNER_CPUS` is LXD's `limits.cpu`: how many threads a container may use, e.g. `12`, or which, e.g. `8-15,24-31`. Containers given a number each can together keep the whole processor busy, and hot, when their jobs run at once. Given the same threads, they share those, and the rest stay free for the machine's other work: a job is slower only while another runs. To change a container already made, with no restart:

```
lxc config set charming-runner limits.cpu 8-15,24-31
```

`lscpu --extended` says which threads are one core's: name both of each. The script sets it only as it makes a container, so running it again leaves it alone.

## Taking it away

```
gh api -X DELETE repos/charming-rpg/charming-rpg/actions/runners/<id>
lxc delete --force charming-runner
sudo systemctl disable --now lxdbr0-docker.service
```

`gh api repos/charming-rpg/charming-rpg/actions/runners` gives the runner's
id.
