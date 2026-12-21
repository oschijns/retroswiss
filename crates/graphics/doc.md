# Graphics encoder

While using tiles and sprites, each retro console has its own encoding scheme
for graphical assets. This tool is intended to take a modern image format
(bitmap, PNG, Aseprite, Tiled). And convert it into a tileset and source code
so that it can be directly used in a retro console game project without further
manual work.

## Supported hardwares

- _NES / Famicom_
- _SNES / Super Famicom_
- _GameBoy & GameBoy Color_
- _PC-Engine_
- _WonderSwan_
- _MasterSystem_
- _Genesis / MegaDrive_
- _NeoGeo Pocket_
- _NeoGeo_

## Usage

This tool uses a manifest file to collect all the graphical assets of your
project and combine them into a unified tileset. To reconstruct the initial
artwork on the target console, you should define additional _Tera_ (_Jinja_)
templates to properly layout the tile indexes and attributes.
