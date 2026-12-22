"""Seamless textures from any diffusion model, by rolling.

RollingSeamless wraps a model so that at each step the latent is rolled by an
offset worked out from the step's timestep (so the same run gives the same
picture), denoised, and rolled back. The edge where the picture wraps is
somewhere inside it at every step, so the model heals it as it would any
other part, and the picture comes out periodic.

VAEDecodeCircular decodes a latent padded with itself on every side, then
cuts the padding off, so the decoder sees across the wrap too.
"""
import hashlib

import torch
import torch.nn.functional as F


def offsets(timestep, height, width):
    key = f"{float(timestep.flatten()[0]):.6f}".encode()
    digest = hashlib.sha256(key).digest()
    return (int.from_bytes(digest[:4], "little") % height,
            int.from_bytes(digest[4:8], "little") % width)


class RollingSeamless:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {"model": ("MODEL",)}}

    RETURN_TYPES = ("MODEL",)
    FUNCTION = "patch"
    CATEGORY = "seamless"

    def patch(self, model):
        patched = model.clone()

        def wrapper(apply_model, args):
            x = args["input"]
            dy, dx = offsets(args["timestep"], x.shape[-2], x.shape[-1])
            rolled = torch.roll(x, shifts=(dy, dx), dims=(-2, -1))
            out = apply_model(rolled, args["timestep"], **args["c"])
            return torch.roll(out, shifts=(-dy, -dx), dims=(-2, -1))

        patched.set_model_unet_function_wrapper(wrapper)
        return (patched,)


class VAEDecodeCircular:
    @classmethod
    def INPUT_TYPES(cls):
        return {"required": {"samples": ("LATENT",), "vae": ("VAE",),
                             "pad": ("INT", {"default": 8, "min": 1, "max": 64})}}

    RETURN_TYPES = ("IMAGE",)
    FUNCTION = "decode"
    CATEGORY = "seamless"

    def decode(self, samples, vae, pad):
        latent = samples["samples"]
        padded = F.pad(latent, (pad, pad, pad, pad), mode="circular")
        image = vae.decode(padded)
        scale = image.shape[-3] // padded.shape[-2]
        cut = pad * scale
        return (image[..., cut:image.shape[-3] - cut, cut:image.shape[-2] - cut, :],)


NODE_CLASS_MAPPINGS = {"RollingSeamless": RollingSeamless, "VAEDecodeCircular": VAEDecodeCircular}
