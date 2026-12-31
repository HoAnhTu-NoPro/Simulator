//! Writes the parts of the CODESYS samples that follow from the tables: data
//! types, global variables, the program that moves the axes, and the script that
//! makes the project. Only `FB_<tag>` is written by hand.

use super::*;
use std::fmt::Write;
use std::path::Path;

const PLC: &str = include_str!("template/PLC.st");
const SCRIPT: &str = include_str!("template/tao_project.py");
/// The first scripts install the ESI and make the two older machines.
const FIRST_SCRIPT: usize = 4;

/// Writes the files of every machine into the folder `codesys` of the sources.
pub fn write(folder: &Path) -> std::io::Result<()> {
    for (name, text) in SPECS.iter().enumerate().flat_map(|(i, s)| files(s, i)) {
        std::fs::write(folder.join(name), text)?;
    }
    Ok(())
}

/// Names and contents of the files of machine `i`.
pub fn files(s: &Spec, i: usize) -> Vec<(String, String)> {
    let tag = s.tag;
    let place = |n: u8, list: usize| {
        let channels = |m: &Module<u8, u8>| [m.inputs, m.outputs][list];
        let found = s.modules.iter().find_map(|m| Some((m.name, channels(m).iter().position(|&k| k == n)? + 1)));
        found.map_or(s.slave.to_string(), |(m, k)| format!("{m}, {} {k}", ["DI", "DO"][list]))
    };
    let inputs: Vec<_> = (1..).zip(PANEL_IN.iter().chain(s.inputs)).map(|(n, w)| (format!("b{}", w.var), "BOOL", format!("{}: {}", place(n, 0), w.name))).collect();
    let mut outputs: Vec<_> = (1..).zip(s.outputs).map(|(n, w)| (format!("b{}", w.var), "BOOL", format!("{}: {}", place(n, 1), w.name))).collect();
    outputs.extend(PANEL_OUT.iter().map(|w| (format!("b{}", w.var), "BOOL", format!("{}: {}", s.slave, w.name))));
    let entries: Vec<_> = s.entries.iter().filter(|e| e.plc()).map(|e| (e.var.to_string(), "REAL", format!("{}, {}{}", e.section, e.label, if e.unit.is_empty() { String::new() } else { format!(" ({})", e.unit.trim()) }))).collect();
    let mut errors = "1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O".to_string();
    s.errors.iter().for_each(|(n, t)| write!(errors, ", {n} {}", lower(t)).unwrap());
    let mut reports = vec![("nRunning".to_string(), "UINT", "1: đang chạy".to_string()), ("nErrorID".into(), "UINT", errors)];
    reports.extend(s.stations.iter().map(|k| (format!("nStep{}", k.var), "UINT", format!("bước: {}", lower(k.name)))));
    reports.extend(s.counters.iter().map(|c| (format!("n{}", c.var), "UINT", lower(c.name))));

    let machine = lower(s.title);
    let mut out = vec![
        (format!("ST_Vao{tag}.st"), structure(&format!("ST_Vao{tag}"), &format!("Tín hiệu vào của máy {machine}. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm."), &inputs)),
        (format!("ST_Ra{tag}.st"), structure(&format!("ST_Ra{tag}"), &format!("Tín hiệu ra của máy {machine}. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm."), &outputs)),
        (format!("ST_CongThuc{tag}.st"), structure(&format!("ST_CongThuc{tag}"), &format!("Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh \"Recipe ...\" của slave {}.", s.slave), &entries)),
        (format!("ST_TrangThai{tag}.st"), structure(&format!("ST_TrangThai{tag}"), &format!("Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh \"PLC ...\" của slave {}.", s.slave), &reports)),
    ];
    let axes = s.axes.each_ref().map(|a| a.var);
    out.push((
        format!("GVL_{tag}.st"),
        format!(
            "(* Dùng thay GVL_AxisSim trong project {machine} *)\nVAR_GLOBAL\n    stVao       : ST_Vao{tag};\n    stRa        : ST_Ra{tag};\n    stCongThuc  : ST_CongThuc{tag};\n    stTrangThai : ST_TrangThai{tag};\n    {} : ST_LenhTay;\n    {} : ST_TrangThaiTay;\nEND_VAR\n",
            axes.map(|a| format!("stLenh{a}")).join(", "),
            axes.map(|a| format!("stTrangThai{a}")).join(", "),
        ),
    ));
    let io = s.modules.iter().map(|m| format!("{}.wState = ETC_SLAVE_STATE.ETC_SLAVE_OPERATIONAL", m.name)).collect::<Vec<_>>().join("\n    AND ");
    let fill = |mut text: String| {
        for (k, a) in axes.iter().enumerate() {
            text = text.replace(&format!("{{A{}}}", k + 1), a);
        }
        text.replace("{TAG}", tag).replace("{UPPER}", &tag.to_uppercase()).replace("{MACHINE}", &machine).replace("{IO}", &io)
    };
    out.push((format!("PLC_{}.st", tag.to_uppercase()), fill(PLC.into())));

    // The script: the channels of the panel, and those of each module.
    let kind = kind(s);
    let used = kind.tx[0].3.iter().filter(|e| e.index != 0);
    let variables = s.panel_variables();
    let split = 5 + entries.len();
    let mut panel = String::new();
    let lamps = kind.rx[0].3.iter().filter(|e| e.index != 0);
    for (e, (_, v)) in used.zip(&variables[..split]).chain(lamps.zip(&variables[split..])) {
        writeln!(panel, "    \"{}\": \"{v}\",", e.name).unwrap();
    }
    let mut modules = String::new();
    for m in s.modules {
        writeln!(modules, "    (\"{}\", {{", m.name).unwrap();
        for (k, &n) in m.inputs.iter().enumerate() {
            writeln!(modules, "        \"DI {}\": \"stVao.b{}\",", k + 1, s.input(n).var).unwrap();
        }
        for (k, &n) in m.outputs.iter().enumerate() {
            writeln!(modules, "        \"DO {}\": \"stRa.b{}\",", k + 1, s.output(n).var).unwrap();
        }
        writeln!(modules, "    }}),").unwrap();
    }
    let script = fill(SCRIPT.into())
        .replace("{SLAVE}", s.slave)
        .replace("{PRODUCT}", &format!("{:08X}{:08X}", kind.product, kind.revision))
        .replace("{PANEL}\n", &panel)
        .replace("{MODULES}\n", &modules)
        .replace("{COUNT}", &s.modules.len().to_string());
    out.push((format!("tao-project/{:02}_tao_{}.py", FIRST_SCRIPT + i, s.id), script));
    out
}

/// The first letter small, unless it begins an abbreviation.
fn lower(t: &str) -> String {
    let mut c = t.chars();
    match (c.next(), c.next()) {
        (Some(a), Some(b)) if !b.is_uppercase() => a.to_lowercase().chain([b]).chain(c).collect(),
        _ => t.into(),
    }
}

fn structure(name: &str, note: &str, fields: &[(String, &str, String)]) -> String {
    let w = fields.iter().map(|f| f.0.len()).max().unwrap_or(0) + 1;
    let mut out = format!("(* {note} *)\nTYPE {name} :\nSTRUCT\n");
    for (var, ty, note) in fields {
        writeln!(out, "    {var:w$}: {ty};  (* {note} *)").unwrap();
    }
    out + "END_STRUCT\nEND_TYPE\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a change of a table: `cargo run -- --codesys codesys`.
    #[test]
    fn the_samples_follow_the_tables() {
        for (i, s) in SPECS.iter().enumerate() {
            for (name, text) in files(s, i) {
                let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("codesys").join(&name);
                let found = std::fs::read_to_string(&path).unwrap_or_default();
                assert!(found.replace("\r\n", "\n") == text, "{name} is out of date; run `cargo run -- --codesys codesys`");
                assert!(!text.contains(['{', '}']) || name.ends_with(".py"), "{name}");
            }
        }
    }
}
