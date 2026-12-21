//! Process pictures to generate a unified tileset

use clap::{self, Parser};
use minijinja::Environment;
use retroswiss_common::{
    anyhow,
    image::EncodableLayout,
    manifest::{Manifest as _, load_manifest},
};
use retroswiss_graphics::{
    manifest::Manifest,
    process::{
        builder::process_stack, encode::EncodeTileData, prepare::prepare,
        serialize::SerializeTileSet as _,
    },
    profile::Profile,
    template::{self, render},
};
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

/// Command-line interface
#[derive(Debug, clap::Parser)]
struct Cli {
    /// Path to the manifest file to load.
    /// If not specified, defaults to `tileset.manifest.toml` in the current directory.
    #[clap(short, long)]
    manifest: Option<OsString>,

    /// Output directory override.
    /// If not specified, defaults to `output` next to the manifest file.
    #[clap(short, long)]
    output: Option<OsString>,
}

fn main() -> Result<(), anyhow::Error> {
    // Read command-line arguments
    let args = Cli::parse();

    // Get the current directory
    let current_directory = env::current_dir()?;

    // Load the manifest
    let man_path = if let Some(path) = &args.manifest {
        PathBuf::from(path)
    } else {
        current_directory.join("manifest.toml")
    };
    let manifest = load_manifest::<Manifest, _>(&man_path)?;

    // Create a profile for the target hardware
    let profile = Profile::new(
        manifest.config.system,
        manifest.config.kind,
        manifest.config.bit_plane.as_deref(),
        manifest.config.sprite_size.as_deref(),
    )?;

    // Where to write the output?
    let out_path = if let Some(output) = args.output {
        Path::new(&output).to_path_buf().canonicalize()?
    } else if let Some(output) = &manifest.config.output {
        manifest.evaluate_path(output)
    } else {
        current_directory.join("output")
    };

    // We need a renderer for generating the sources
    let mut env = Environment::new();
    template::setup(
        &mut env,
        manifest.get_path(),
        manifest.templating.as_ref(),
        profile.long_word(),
    )?;

    // Create the input stack to process and generate the output stack
    let input = prepare(profile, &manifest)?;
    template::load_templates(&mut env, manifest.get_path(), &input.stack)?;
    let output = process_stack(&input)?;

    // serialize the result
    let bits = profile.serialize(&output.tileset);
    let out_path = Path::new(&out_path).to_path_buf().canonicalize()?;
    let mut file = File::create(out_path.join("tileset.chr"))?;
    file.write_all(bits.as_bytes())?;

    // serialize the output stack
    for entry in &output.entries {
        // Generate the output JSON if requested
        if entry.output_json {
            let mut path_file = out_path.join(entry.name.as_ref());
            path_file.set_extension("json");
            let mut file = File::create(path_file)?;
            serde_json::to_writer_pretty(&mut file, &entry.image)?;
        }

        // Generate the source file if requested
        if let Some(template) = &entry.template
            && let Some(temp_name) = template.file_name().and_then(|t| t.to_str())
        {
            // Construct the output file
            let mut path_file = out_path.join(entry.name.as_ref());
            if let Some(ext) = template.extension() {
                path_file.set_extension(ext);
            }
            let mut file = BufWriter::new(File::create(path_file)?);

            // Render the template to the file
            render(&env, temp_name, &entry.image, &mut file)?;
        }
    }

    Ok(())
}
