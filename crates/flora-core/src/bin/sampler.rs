//! `sampler`: reads one species file, prints it resolved, says what is wrong with it, and
//! writes its mesh as `.obj` beside it.

use flora_core::foliage::MAX_CARDS;
use flora_core::growth::MAX_NODES;
use flora_core::growth::trunk::shaped;
use flora_core::mesh::obj::to_obj;
use flora_core::mesh::tree::of_tree;
use flora_core::species::classes::advise;
use flora_core::species::{Foliage, load};
use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Success.
const EXIT_OK: u8 = 0;
/// Bad input, or a file that can't be read or written: the messages go to stderr.
const EXIT_INVALID: u8 = 1;
/// Bad arguments: the usage line goes to stderr.
const EXIT_USAGE: u8 = 2;
/// The one way to call `sampler`.
const USAGE: &str = "usage: sampler <species.json>";
/// The mesh file's extension, in place of the input's.
const MESH_EXTENSION: &str = "obj";
/// The extension of the file the mesh is written to before it is renamed into place.
const UNFINISHED_EXTENSION: &str = "obj.unfinished";

/// What a run that read the species prints: data on stdout, advice for people on stderr.
struct Sampled {
    /// The resolved species, as JSON.
    out: String,
    /// Advice, then the line naming the mesh written, or why it couldn't be.
    err: String,
    /// `EXIT_OK`, or `EXIT_INVALID` when the mesh couldn't be written.
    code: u8,
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(Sampled { out, err, code }) => {
            let printed = std::io::stdout().write_all(out.as_bytes());
            std::io::stderr().write_all(err.as_bytes()).ok();
            // A reader that stops early (`| head`) is not a failure; any other lost output is.
            match printed {
                Err(e) if e.kind() != ErrorKind::BrokenPipe => ExitCode::from(EXIT_INVALID),
                _ => ExitCode::from(code),
            }
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

fn run(args: &[OsString]) -> Result<Sampled, (u8, String)> {
    let [path] = args else {
        return Err((EXIT_USAGE, USAGE.to_owned()));
    };
    let path = Path::new(path);
    let shown = path.display();
    let mesh_path = mesh_path_for(path).ok_or_else(|| {
        (
            EXIT_INVALID,
            format!("{shown} would be overwritten by its own mesh; rename it."),
        )
    })?;
    let json = std::fs::read_to_string(path)
        .map_err(|e| (EXIT_INVALID, format!("cannot read {shown}: {e}.")))?;
    let resolved = load(&json).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    let advice = advise(&resolved);
    let tree = shaped(&resolved);
    let grown = of_tree(&tree, &resolved);
    let foliage_cut_off = (grown.cards.len() == MAX_CARDS).then(|| {
        format!(
            "The foliage was cut off at {MAX_CARDS} cards; a lower {} or form.depth lets it finish.",
            fields_that_thin(&resolved.foliage)
        )
    });
    // A file can't hold a shader to turn the cards.
    let mesh = grown.with_flat_cards();
    let (code, wrote) = match write_in_place(&mesh_path, &to_obj(&mesh)) {
        Ok(()) => (
            EXIT_OK,
            format!(
                "wrote {}: {} vertices, {} triangles\n",
                mesh_path.display(),
                mesh.positions.len(),
                mesh.triangle_count()
            ),
        ),
        Err(e) => (
            EXIT_INVALID,
            format!("cannot write {}: {e}.\n", mesh_path.display()),
        ),
    };
    let out =
        serde_json::to_string_pretty(&resolved).expect("a resolved species serializes") + "\n";
    let tree_cut_off = tree.capped.then(|| {
        format!(
            "The tree was cut off at {MAX_NODES} branches; a lower form.depth or form.kids lets it finish."
        )
    });
    let err = advice
        .warnings
        .iter()
        .chain(&tree_cut_off)
        .chain(&foliage_cut_off)
        .map(|warning| format!("warning: {warning}\n"))
        .chain(
            advice
                .alien
                .iter()
                .map(|trait_| format!("alien: {trait_}\n")),
        )
        .chain(std::iter::once(wrote))
        .collect();
    Ok(Sampled { out, err, code })
}

/// The fields that set how many cards this kind of foliage has; another kind's would be refused.
fn fields_that_thin(foliage: &Foliage) -> &'static str {
    match foliage {
        Foliage::Needles(_) => "foliage.density",
        Foliage::Leaves(_) => "foliage.perTip",
        Foliage::Mixed { .. } | Foliage::None => "foliage.density, foliage.perTip",
    }
}

/// Puts `text` at `path` by writing a new file beside it, syncing it to disk and renaming that over
/// `path`, so a crash leaves the old file or the whole new one. A link already at `path` is
/// replaced, never written through, so the file it points to (perhaps the input) is left as it was.
///
/// - `path`: where the text goes.
/// - `text`: the file's contents.
///
/// Returns `Ok`, or the error that stopped it; the unfinished file is then removed. An
/// unfinished file left by an earlier run is removed first (a link there, not what it points to).
fn write_in_place(path: &Path, text: &str) -> std::io::Result<()> {
    let unfinished = path.with_extension(UNFINISHED_EXTENSION);
    match std::fs::remove_file(&unfinished) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&unfinished)?;
    (&file)
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&unfinished, path))
        .inspect_err(|_| {
            std::fs::remove_file(&unfinished).ok();
        })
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
