//! `sampler`: reads one species file, prints it resolved, says what is wrong with it, and
//! writes its sunflower as `.obj` beside it.

use flora_core::mesh::obj::to_obj;
use flora_core::mesh::sunflower::sunflower;
use flora_core::species::classes::advise;
use flora_core::species::load;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Bad input, or a file that can't be read or written: the messages go to stderr.
const EXIT_INVALID: u8 = 1;
/// Bad arguments: the usage line goes to stderr.
const EXIT_USAGE: u8 = 2;
/// The one way to call `sampler`.
const USAGE: &str = "usage: sampler <species.json>";
/// The mesh file's extension, in place of the input's.
const MESH_EXTENSION: &str = "obj";

/// What a successful run prints: data on stdout, advice for people on stderr.
struct Sampled {
    /// The resolved species, as JSON.
    out: String,
    /// Advice, then the line naming the mesh written.
    err: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(Sampled { out, err }) => {
            print!("{out}");
            eprint!("{err}");
            ExitCode::SUCCESS
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

fn run(args: &[String]) -> Result<Sampled, (u8, String)> {
    let [path] = args else {
        return Err((EXIT_USAGE, USAGE.to_owned()));
    };
    let mesh_path = mesh_path_for(Path::new(path)).ok_or_else(|| {
        (
            EXIT_INVALID,
            format!("{path} would be overwritten by its own mesh; rename it."),
        )
    })?;
    let json = std::fs::read_to_string(path)
        .map_err(|e| (EXIT_INVALID, format!("cannot read {path}: {e}.")))?;
    let resolved = load(&json).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    let advice = advise(&resolved);
    let mesh = sunflower(&resolved);
    std::fs::write(&mesh_path, to_obj(&mesh)).map_err(|e| {
        (
            EXIT_INVALID,
            format!("cannot write {}: {e}.", mesh_path.display()),
        )
    })?;
    let wrote = format!(
        "wrote {}: {} vertices, {} triangles\n",
        mesh_path.display(),
        mesh.positions.len(),
        mesh.triangle_count()
    );
    let out =
        serde_json::to_string_pretty(&resolved).expect("a resolved species serializes") + "\n";
    let err = advice
        .warnings
        .iter()
        .map(|warning| format!("warning: {warning}\n"))
        .chain(
            advice
                .alien
                .iter()
                .map(|trait_| format!("alien: {trait_}\n")),
        )
        .chain(std::iter::once(wrote))
        .collect();
    Ok(Sampled { out, err })
}

/// Where the mesh of the species at `input` goes: beside it, extension `obj`.
///
/// - `input`: the species file's path.
///
/// Returns the mesh's path, or `None` when that is the input itself (its extension is already
/// `obj`, in any case), so the input is never overwritten.
fn mesh_path_for(input: &Path) -> Option<PathBuf> {
    match input.extension() {
        Some(extension) if extension.eq_ignore_ascii_case(MESH_EXTENSION) => None,
        _ => Some(input.with_extension(MESH_EXTENSION)),
    }
}
