use std::collections::BTreeMap;
use std::io::BufReader;
use std::process::ExitCode;

use rerun::external::re_log_encoding::DecoderApp;
use rerun::log::{Chunk, LogMsg};

fn rows_per_entity(path: &str) -> Result<BTreeMap<String, usize>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let decoder = DecoderApp::decode_eager(BufReader::new(file))
        .map_err(|e| format!("decode {path}: {e}"))?;
    let mut rows = BTreeMap::new();
    for msg in decoder {
        let msg = msg.map_err(|e| format!("decode {path}: {e}"))?;
        if let LogMsg::ArrowMsg(_, arrow_msg) = msg {
            let chunk =
                Chunk::from_arrow_msg(&arrow_msg).map_err(|e| format!("chunk in {path}: {e}"))?;
            if chunk.entity_path().is_reserved() {
                continue;
            }
            *rows.entry(chunk.entity_path().to_string()).or_insert(0) += chunk.num_rows();
        }
    }
    Ok(rows)
}

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: rrd_entities <file.rrd>");
        return ExitCode::from(2);
    };
    match rows_per_entity(&path) {
        Ok(rows) => {
            for (entity, n) in rows {
                println!("{entity}\t{n}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("rrd_entities: {e}");
            ExitCode::FAILURE
        }
    }
}
