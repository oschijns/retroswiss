# Graphics encoder

While using tiles and sprites, each retro console has its own encoding scheme
for graphical assets. This tool is intended to take a modern image format
(bitmap, PNG, Aseprite, Tiled). And convert it into a tileset and source code
so that it can be directly used in a retro console game project without further
manual work.

## Supported hardwares

- _Nintendo NES / Famicom_
- _Nintendo SNES / Super Famicom_
- _Nintendo GameBoy & GameBoy Color_
- _Nintendo VirtualBoy_
- _Nintendo GameBoy Advance_
- _NEC PC-Engine_
- _Bandai WonderSwan_
- _SEGA MasterSystem_
- _SEGA Genesis / MegaDrive_
- _SNK NeoGeo Pocket_
- _SNK NeoGeo_

### To consider

- _Nintendo_ 64
- _Nintendo DS_
- _SEGA 32X_
- _SEGA Saturn_
- _Sony Playstation_

## Usage

This tool uses a manifest file to collect all the graphical assets of your
project and combine them into a unified tileset. To reconstruct the initial
artwork on the target console, you should define additional _Tera_ (_Jinja_)
templates to properly layout the tile indexes and attributes.
