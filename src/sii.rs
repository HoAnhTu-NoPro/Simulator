//! Identity, default process data and EEPROM image of the simulated devices.
//!
//! `esi` writes the description that CODESYS imports from the same tables.

/// A private test value, not a vendor ID assigned by the EtherCAT Technology Group.
pub const VENDOR_ID: u32 = 0x0E00_0402;

/// Mapping object: index, sync manager, title, entries.
pub type Pdo = (u16, u8, &'static str, &'static [PdoEntry]);

/// What distinguishes one type of slave from another.
pub struct Kind {
    pub product: u32,
    pub revision: u32,
    pub name: &'static str,
    title: &'static str,
    /// Follows the CiA 402 drive profile.
    drive: bool,
    pub rx: &'static [Pdo],
    pub tx: &'static [Pdo],
}

impl Kind {
    /// The operator panel of a machine that a table describes.
    pub fn panel(product: u32, name: &'static str, title: &'static str, rx: &'static [PdoEntry], tx: &'static [PdoEntry]) -> Kind {
        let rx = Box::leak(Box::new([(0x1600, 2, "Machine outputs", rx)]));
        let tx = Box::leak(Box::new([(0x1A00, 3, "Machine inputs", tx)]));
        Kind { product, revision: 0x0001_0000, name, title, drive: false, rx, tx }
    }
}

pub const DRIVE: Kind = Kind {
    product: 0x0004_0201,
    revision: 0x0002_0000,
    name: "AXISSIM-L1",
    title: "AxisSim linear servo axis (CiA402)",
    drive: true,
    rx: &[(0x1600, 2, "Drive outputs", RX_PDO), (0x1601, 2, "Panel feedback", PANEL_RX)],
    tx: &[(0x1A00, 3, "Drive inputs", TX_PDO), (0x1A01, 3, "Panel commands", PANEL_TX)],
};

/// Commands for two interpolated axes. It has no motor of its own.
pub const PAIR: Kind = Kind {
    product: 0x0004_0202,
    revision: 0x0001_0000,
    name: "AXISSIM-2D",
    title: "AxisSim two-axis interpolation panel",
    drive: false,
    rx: &[(0x1600, 2, "Interpolation feedback", GROUP_RX)],
    tx: &[(0x1A00, 3, "Interpolation commands", PAIR_TX)],
};

/// Commands for a robot of three linear axes.
pub const ROBOT: Kind = Kind {
    product: 0x0004_0203,
    revision: 0x0001_0000,
    name: "AXISSIM-3D",
    title: "AxisSim three-axis robot panel",
    drive: false,
    rx: &[(0x1600, 2, "Robot feedback", GROUP_RX)],
    tx: &[(0x1A00, 3, "Robot commands", ROBOT_TX)],
};

/// Commands for an arm of six joints.
pub const ARM: Kind = Kind {
    product: 0x0004_0204,
    revision: 0x0001_0000,
    name: "AXISSIM-6R",
    title: "AxisSim six-axis arm panel",
    drive: false,
    rx: &[(0x1600, 2, "Arm feedback", GROUP_RX)],
    tx: &[(0x1A00, 3, "Arm commands", ARM_TX)],
};

/// Buttons, lamps and settings of the palletizer.
pub const PALLET: Kind = Kind {
    product: 0x0004_0205,
    revision: 0x0001_0000,
    name: "AXISSIM-PAL",
    title: "AxisSim palletizer operator panel",
    drive: false,
    rx: &[(0x1600, 2, "Palletizer outputs", PALLET_RX)],
    tx: &[(0x1A00, 3, "Palletizer inputs", PALLET_TX)],
};

/// Buttons, lamps and settings of the pick and place machine.
pub const PICK: Kind = Kind {
    product: 0x0004_0207,
    revision: 0x0001_0000,
    name: "AXISSIM-PNP",
    title: "AxisSim pick and place operator panel",
    drive: false,
    rx: &[(0x1600, 2, "Pick and place outputs", PICK_RX)],
    tx: &[(0x1A00, 3, "Pick and place inputs", PICK_TX)],
};

/// A remote I/O module for any station.
pub const IO: Kind = Kind {
    product: 0x0004_0206,
    revision: 0x0001_0000,
    name: "AXISSIM-IO16",
    title: "AxisSim remote I/O 16DI 16DO",
    drive: false,
    rx: &[(0x1600, 2, "Digital outputs", IO_RX)],
    tx: &[(0x1A00, 3, "Digital inputs", IO_TX)],
};

pub const MBX_OUT: usize = 0x1000;
pub const MBX_IN: usize = 0x1080;
pub const MBX_SIZE: usize = 128;
const PDO_OUT: usize = 0x1100;
const PDO_IN: usize = 0x1400;

pub struct PdoEntry {
    pub index: u16,
    pub sub: u8,
    pub bits: u8,
    pub name: &'static str,
    /// CoE data type number.
    typ: u8,
}

const fn e(index: u16, bits: u8, name: &'static str, typ: u8) -> PdoEntry {
    PdoEntry { index, sub: 0, bits, name, typ }
}
const fn sub(index: u16, sub: u8, bits: u8, name: &'static str, typ: u8) -> PdoEntry {
    PdoEntry { index, sub, bits, name, typ }
}

impl PdoEntry {
    /// A bit, a number of 16 bits or a REAL.
    pub fn new(index: u16, sub: u8, name: &'static str, typ: u8) -> PdoEntry {
        PdoEntry { index, sub, bits: [32, 1][(typ == BOOL) as usize] >> (typ == UINT) as u8, name, typ }
    }
    pub fn gap(bits: u8) -> PdoEntry {
        e(0, bits, "", 0)
    }

    pub fn code(&self) -> u32 {
        (self.index as u32) << 16 | (self.sub as u32) << 8 | self.bits as u32
    }

    pub fn key(&self) -> u32 {
        self.code() >> 8
    }

    /// IEC name of the data type.
    pub fn type_name(&self) -> &'static str {
        match self.typ {
            BOOL => "BOOL",
            SINT => "SINT",
            INT => "INT",
            DINT => "DINT",
            UINT => "UINT",
            UDINT => "UDINT",
            _ => "REAL",
        }
    }
}

pub const BOOL: u8 = 1;
const SINT: u8 = 2;
const INT: u8 = 3;
const DINT: u8 = 4;
pub const UINT: u8 = 6;
const UDINT: u8 = 7;
pub const REAL: u8 = 8;

pub const RX_PDO: &[PdoEntry] = &[
    e(0x6040, 16, "Controlword", UINT),
    e(0x6060, 8, "Modes of operation", SINT),
    e(0, 8, "", 0),
    e(0x607A, 32, "Target position", DINT),
    e(0x60FF, 32, "Target velocity", DINT),
    e(0x6071, 16, "Target torque", INT),
    e(0x60B8, 16, "Touch probe function", UINT),
];

pub const TX_PDO: &[PdoEntry] = &[
    e(0x6041, 16, "Statusword", UINT),
    e(0x6061, 8, "Modes of operation display", SINT),
    e(0, 8, "", 0),
    e(0x6064, 32, "Position actual value", DINT),
    e(0x606C, 32, "Velocity actual value", DINT),
    e(0x6077, 16, "Torque actual value", INT),
    e(0x603F, 16, "Error code", UINT),
    e(0x60F4, 32, "Following error actual value", DINT),
    e(0x60FD, 32, "Digital inputs", UDINT),
    e(0x60B9, 16, "Touch probe status", UINT),
    e(0x60BA, 32, "Touch probe position 1 positive value", DINT),
];

/// Buttons and entries of the window, sent to the PLC.
pub const PANEL_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "Panel power", BOOL),
    sub(0x2000, 2, 1, "Panel stop", BOOL),
    sub(0x2000, 3, 1, "Panel jog negative", BOOL),
    sub(0x2000, 4, 1, "Panel jog positive", BOOL),
    sub(0x2000, 5, 1, "Panel move", BOOL),
    sub(0x2000, 6, 1, "Panel shuttle", BOOL),
    sub(0x2000, 7, 1, "Panel home", BOOL),
    sub(0x2000, 8, 1, "Panel reset", BOOL),
    e(0, 8, "", 0),
    sub(0x2001, 1, 32, "Panel velocity (mm/s)", REAL),
    sub(0x2001, 2, 32, "Panel acceleration (mm/s2)", REAL),
    sub(0x2001, 3, 32, "Panel target position (mm)", REAL),
    sub(0x2001, 4, 32, "Panel point A (mm)", REAL),
    sub(0x2001, 5, 32, "Panel point B (mm)", REAL),
    sub(0x2001, 6, 32, "Panel dwell time (s)", REAL),
    sub(0x2001, 7, 32, "Panel lower limit (mm)", REAL),
    sub(0x2001, 8, 32, "Panel upper limit (mm)", REAL),
];

/// What the PLC program reports back to the window.
pub const PANEL_RX: &[PdoEntry] = &[
    sub(0x2010, 1, 1, "PLC powered", BOOL),
    sub(0x2010, 2, 1, "PLC busy", BOOL),
    sub(0x2010, 3, 1, "PLC done", BOOL),
    sub(0x2010, 4, 1, "PLC homed", BOOL),
    sub(0x2010, 5, 1, "PLC error", BOOL),
    e(0, 3, "", 0),
    e(0, 8, "", 0),
    e(0x2011, 16, "PLC error ID", UINT),
];

/// Buttons and entries of the interpolation view, sent to the PLC.
pub const PAIR_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "Path line", BOOL),
    sub(0x2000, 2, 1, "Path arc", BOOL),
    sub(0x2000, 3, 1, "Path circle", BOOL),
    sub(0x2000, 4, 1, "Path stop", BOOL),
    sub(0x2000, 5, 1, "Path reset", BOOL),
    sub(0x2000, 6, 1, "Path clockwise", BOOL),
    sub(0x2000, 7, 1, "Path large arc", BOOL),
    sub(0x2000, 8, 1, "Path repeat", BOOL),
    e(0, 8, "", 0),
    sub(0x2002, 1, 16, "Path axis 1 number", UINT),
    sub(0x2002, 2, 16, "Path axis 2 number", UINT),
    sub(0x2001, 1, 32, "Path velocity (mm/s)", REAL),
    sub(0x2001, 2, 32, "Path acceleration (mm/s2)", REAL),
    sub(0x2001, 3, 32, "Path target 1 (mm)", REAL),
    sub(0x2001, 4, 32, "Path target 2 (mm)", REAL),
    sub(0x2001, 5, 32, "Path radius (mm)", REAL),
    sub(0x2001, 6, 32, "Path center 1 (mm)", REAL),
    sub(0x2001, 7, 32, "Path center 2 (mm)", REAL),
    sub(0x2001, 8, 32, "Path dwell time (s)", REAL),
];

/// Buttons and entries of the robot view, sent to the PLC.
pub const ROBOT_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "Path line", BOOL),
    sub(0x2000, 2, 1, "Path arc", BOOL),
    sub(0x2000, 3, 1, "Path circle", BOOL),
    sub(0x2000, 4, 1, "Path stop", BOOL),
    sub(0x2000, 5, 1, "Path reset", BOOL),
    e(0, 2, "", 0),
    sub(0x2000, 8, 1, "Path repeat", BOOL),
    e(0, 8, "", 0),
    sub(0x2001, 1, 32, "Path velocity (mm/s)", REAL),
    sub(0x2001, 2, 32, "Path acceleration (mm/s2)", REAL),
    sub(0x2001, 3, 32, "Path target X (mm)", REAL),
    sub(0x2001, 4, 32, "Path target Y (mm)", REAL),
    sub(0x2001, 5, 32, "Path target Z (mm)", REAL),
    sub(0x2001, 6, 32, "Path via X (mm)", REAL),
    sub(0x2001, 7, 32, "Path via Y (mm)", REAL),
    sub(0x2001, 8, 32, "Path via Z (mm)", REAL),
    sub(0x2001, 9, 32, "Path dwell time (s)", REAL),
];

/// Buttons and entries of the arm, sent to the PLC. The lengths of the links go
/// along, so that the PLC computes with the arm that the window draws.
pub const ARM_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "Arm line", BOOL),
    sub(0x2000, 2, 1, "Arm arc", BOOL),
    sub(0x2000, 3, 1, "Arm circle", BOOL),
    sub(0x2000, 4, 1, "Arm stop", BOOL),
    sub(0x2000, 5, 1, "Arm reset", BOOL),
    sub(0x2000, 6, 1, "Arm joint move", BOOL),
    e(0, 1, "", 0),
    sub(0x2000, 8, 1, "Arm repeat", BOOL),
    e(0, 8, "", 0),
    sub(0x2001, 1, 32, "Arm velocity (mm/s)", REAL),
    sub(0x2001, 2, 32, "Arm acceleration (mm/s2)", REAL),
    sub(0x2001, 3, 32, "Arm joint velocity (deg/s)", REAL),
    sub(0x2001, 4, 32, "Arm joint acceleration (deg/s2)", REAL),
    sub(0x2001, 5, 32, "Arm target J1 (deg)", REAL),
    sub(0x2001, 6, 32, "Arm target J2 (deg)", REAL),
    sub(0x2001, 7, 32, "Arm target J3 (deg)", REAL),
    sub(0x2001, 8, 32, "Arm target J4 (deg)", REAL),
    sub(0x2001, 9, 32, "Arm target J5 (deg)", REAL),
    sub(0x2001, 10, 32, "Arm target J6 (deg)", REAL),
    sub(0x2001, 11, 32, "Arm target X (mm)", REAL),
    sub(0x2001, 12, 32, "Arm target Y (mm)", REAL),
    sub(0x2001, 13, 32, "Arm target Z (mm)", REAL),
    sub(0x2001, 14, 32, "Arm target A (deg)", REAL),
    sub(0x2001, 15, 32, "Arm target B (deg)", REAL),
    sub(0x2001, 16, 32, "Arm target C (deg)", REAL),
    sub(0x2001, 17, 32, "Arm via X (mm)", REAL),
    sub(0x2001, 18, 32, "Arm via Y (mm)", REAL),
    sub(0x2001, 19, 32, "Arm via Z (mm)", REAL),
    sub(0x2001, 20, 32, "Arm dwell time (s)", REAL),
    sub(0x2001, 21, 32, "Arm length base (mm)", REAL),
    sub(0x2001, 22, 32, "Arm length shoulder (mm)", REAL),
    sub(0x2001, 23, 32, "Arm length upper arm (mm)", REAL),
    sub(0x2001, 24, 32, "Arm length elbow (mm)", REAL),
    sub(0x2001, 25, 32, "Arm length forearm (mm)", REAL),
    sub(0x2001, 26, 32, "Arm length tool (mm)", REAL),
];

/// What the PLC program reports back about the path.
pub const GROUP_RX: &[PdoEntry] = &[
    sub(0x2010, 1, 1, "PLC path ready", BOOL),
    sub(0x2010, 2, 1, "PLC path busy", BOOL),
    sub(0x2010, 3, 1, "PLC path done", BOOL),
    sub(0x2010, 4, 1, "PLC path error", BOOL),
    e(0, 4, "", 0),
    e(0, 8, "", 0),
    e(0x2011, 16, "PLC path error ID", UINT),
];

/// Buttons of the palletizer, then the entries of the window.
pub const PALLET_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "DI button start", BOOL),
    sub(0x2000, 2, 1, "DI button stop", BOOL),
    sub(0x2000, 3, 1, "DI button reset", BOOL),
    sub(0x2000, 4, 1, "DI emergency stop OK", BOOL),
    sub(0x2000, 5, 1, "DI machine OK", BOOL),
    e(0, 3, "", 0),
    e(0, 8, "", 0),
    sub(0x2001, 1, 32, "Recipe layers", REAL),
    sub(0x2001, 2, 32, "Recipe bag height (mm)", REAL),
    sub(0x2001, 3, 32, "Recipe turn velocity (deg/s)", REAL),
    sub(0x2001, 4, 32, "Recipe turn acceleration (deg/s2)", REAL),
    sub(0x2001, 5, 32, "Recipe push velocity (mm/s)", REAL),
    sub(0x2001, 6, 32, "Recipe push acceleration (mm/s2)", REAL),
    sub(0x2001, 7, 32, "Recipe hoist velocity (mm/s)", REAL),
    sub(0x2001, 8, 32, "Recipe hoist acceleration (mm/s2)", REAL),
];

/// Lamps, then what the PLC program reports.
pub const PALLET_RX: &[PdoEntry] = &[
    sub(0x2010, 15, 1, "DO lamp green", BOOL),
    sub(0x2010, 16, 1, "DO lamp red", BOOL),
    e(0, 6, "", 0),
    e(0, 8, "", 0),
    sub(0x2011, 1, 16, "PLC running", UINT),
    sub(0x2011, 2, 16, "PLC error ID", UINT),
    sub(0x2011, 3, 16, "PLC step turn", UINT),
    sub(0x2011, 4, 16, "PLC step row", UINT),
    sub(0x2011, 5, 16, "PLC step layer", UINT),
    sub(0x2011, 6, 16, "PLC step pallet", UINT),
    sub(0x2011, 7, 16, "PLC bags in row", UINT),
    sub(0x2011, 8, 16, "PLC rows on plate", UINT),
    sub(0x2011, 9, 16, "PLC layers on pallet", UINT),
    sub(0x2011, 10, 16, "PLC pallets done", UINT),
];

/// Buttons of the pick and place machine, then the entries of the window.
pub const PICK_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "DI button start", BOOL),
    sub(0x2000, 2, 1, "DI button stop", BOOL),
    sub(0x2000, 3, 1, "DI button reset", BOOL),
    sub(0x2000, 4, 1, "DI emergency stop OK", BOOL),
    sub(0x2000, 5, 1, "DI machine OK", BOOL),
    e(0, 3, "", 0),
    e(0, 8, "", 0),
    sub(0x2001, 1, 32, "Recipe columns", REAL),
    sub(0x2001, 2, 32, "Recipe rows", REAL),
    sub(0x2001, 3, 32, "Recipe pitch X (mm)", REAL),
    sub(0x2001, 4, 32, "Recipe pitch Y (mm)", REAL),
    sub(0x2001, 5, 32, "Recipe pick X (mm)", REAL),
    sub(0x2001, 6, 32, "Recipe pick Y (mm)", REAL),
    sub(0x2001, 7, 32, "Recipe pick Z (mm)", REAL),
    sub(0x2001, 8, 32, "Recipe place X (mm)", REAL),
    sub(0x2001, 9, 32, "Recipe place Y (mm)", REAL),
    sub(0x2001, 10, 32, "Recipe place Z (mm)", REAL),
    sub(0x2001, 11, 32, "Recipe reject X (mm)", REAL),
    sub(0x2001, 12, 32, "Recipe reject Y (mm)", REAL),
    sub(0x2001, 13, 32, "Recipe safe Z (mm)", REAL),
    sub(0x2001, 14, 32, "Recipe vacuum time (s)", REAL),
    sub(0x2001, 15, 32, "Recipe XY velocity (mm/s)", REAL),
    sub(0x2001, 16, 32, "Recipe XY acceleration (mm/s2)", REAL),
    sub(0x2001, 17, 32, "Recipe Z velocity (mm/s)", REAL),
    sub(0x2001, 18, 32, "Recipe Z acceleration (mm/s2)", REAL),
];

/// Lamps, then what the PLC program reports.
pub const PICK_RX: &[PdoEntry] = &[
    sub(0x2010, 6, 1, "DO lamp green", BOOL),
    sub(0x2010, 7, 1, "DO lamp red", BOOL),
    e(0, 6, "", 0),
    e(0, 8, "", 0),
    sub(0x2011, 1, 16, "PLC running", UINT),
    sub(0x2011, 2, 16, "PLC error ID", UINT),
    sub(0x2011, 3, 16, "PLC step head", UINT),
    sub(0x2011, 4, 16, "PLC step tray", UINT),
    sub(0x2011, 5, 16, "PLC parts in tray", UINT),
    sub(0x2011, 6, 16, "PLC good parts", UINT),
    sub(0x2011, 7, 16, "PLC rejected parts", UINT),
    sub(0x2011, 8, 16, "PLC trays done", UINT),
];

/// Channels of the I/O module, inputs of the PLC.
pub const IO_TX: &[PdoEntry] = &[
    sub(0x2000, 1, 1, "DI 1", BOOL),
    sub(0x2000, 2, 1, "DI 2", BOOL),
    sub(0x2000, 3, 1, "DI 3", BOOL),
    sub(0x2000, 4, 1, "DI 4", BOOL),
    sub(0x2000, 5, 1, "DI 5", BOOL),
    sub(0x2000, 6, 1, "DI 6", BOOL),
    sub(0x2000, 7, 1, "DI 7", BOOL),
    sub(0x2000, 8, 1, "DI 8", BOOL),
    sub(0x2000, 9, 1, "DI 9", BOOL),
    sub(0x2000, 10, 1, "DI 10", BOOL),
    sub(0x2000, 11, 1, "DI 11", BOOL),
    sub(0x2000, 12, 1, "DI 12", BOOL),
    sub(0x2000, 13, 1, "DI 13", BOOL),
    sub(0x2000, 14, 1, "DI 14", BOOL),
    sub(0x2000, 15, 1, "DI 15", BOOL),
    sub(0x2000, 16, 1, "DI 16", BOOL),
];

/// Channels of the I/O module, outputs of the PLC.
pub const IO_RX: &[PdoEntry] = &[
    sub(0x2010, 1, 1, "DO 1", BOOL),
    sub(0x2010, 2, 1, "DO 2", BOOL),
    sub(0x2010, 3, 1, "DO 3", BOOL),
    sub(0x2010, 4, 1, "DO 4", BOOL),
    sub(0x2010, 5, 1, "DO 5", BOOL),
    sub(0x2010, 6, 1, "DO 6", BOOL),
    sub(0x2010, 7, 1, "DO 7", BOOL),
    sub(0x2010, 8, 1, "DO 8", BOOL),
    sub(0x2010, 9, 1, "DO 9", BOOL),
    sub(0x2010, 10, 1, "DO 10", BOOL),
    sub(0x2010, 11, 1, "DO 11", BOOL),
    sub(0x2010, 12, 1, "DO 12", BOOL),
    sub(0x2010, 13, 1, "DO 13", BOOL),
    sub(0x2010, 14, 1, "DO 14", BOOL),
    sub(0x2010, 15, 1, "DO 15", BOOL),
    sub(0x2010, 16, 1, "DO 16", BOOL),
];

fn pdo_bytes(l: &[Pdo]) -> usize {
    l.iter().flat_map(|p| p.3).map(|e| e.bits as usize).sum::<usize>() / 8
}

struct Strings(Vec<&'static str>);

impl Strings {
    fn id(&mut self, s: &'static str) -> u8 {
        if s.is_empty() {
            return 0;
        }
        let i = self.0.iter().position(|v| *v == s).unwrap_or_else(|| {
            self.0.push(s);
            self.0.len() - 1
        });
        i as u8 + 1
    }
}

pub fn image(kind: &Kind, serial: u32) -> Vec<u8> {
    let mut b = vec![0u8; 0x80];
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(0x00, &0x0C05u16.to_le_bytes()); // PDI control
    put(0x10, &VENDOR_ID.to_le_bytes());
    put(0x14, &kind.product.to_le_bytes());
    put(0x18, &kind.revision.to_le_bytes());
    put(0x1C, &serial.to_le_bytes());
    for (at, v) in [(0x30, MBX_OUT), (0x32, MBX_SIZE), (0x34, MBX_IN), (0x36, MBX_SIZE), (0x38, 4), (0x7C, 15), (0x7E, 1)] {
        put(at, &(v as u16).to_le_bytes()); // 0x38: CoE only, 0x7C: 16 Kibit
    }
    let mut crc = 0xFFu8;
    for v in &b[..14] {
        crc ^= v;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { crc << 1 ^ 0x07 } else { crc << 1 };
        }
    }
    b[14] = crc;

    let mut names = Strings(Vec::new());
    let mut general = [0u8; 32];
    general[0] = names.id("SimDrives");
    general[2] = names.id(kind.name);
    general[3] = names.id(kind.title);
    general[5] = 0x01; // SDO without complete access
    general[16] = 0x11;

    let mut sm = Vec::new();
    for (start, len, ctrl, typ) in [
        (MBX_OUT, MBX_SIZE, 0x26, 1),
        (MBX_IN, MBX_SIZE, 0x22, 2),
        (PDO_OUT, pdo_bytes(kind.rx), 0x64, 3),
        (PDO_IN, pdo_bytes(kind.tx), 0x20, 4),
    ] {
        sm.extend((start as u16).to_le_bytes());
        sm.extend((len as u16).to_le_bytes());
        sm.extend([ctrl, 0, 1, typ]);
    }

    let mut pdos = |list: &[Pdo]| {
        let mut out = Vec::new();
        for &(index, sm, title, l) in list {
            out.extend(index.to_le_bytes());
            out.extend([l.len() as u8, sm, 0, names.id(title), 0, 0]);
            for e in l {
                out.extend(e.index.to_le_bytes());
                out.extend([e.sub, names.id(e.name), e.typ, e.bits, 0, 0]);
            }
        }
        out
    };
    let tx = pdos(kind.tx);
    let rx = pdos(kind.rx);

    let mut strings = vec![names.0.len() as u8];
    for s in &names.0 {
        strings.push(s.len() as u8);
        strings.extend(s.as_bytes());
    }
    for (typ, mut d) in [(10u16, strings), (30, general.to_vec()), (40, vec![1, 2, 3, 0]), (41, sm), (50, tx), (51, rx)] {
        if d.len() % 2 != 0 {
            d.push(0);
        }
        b.extend(typ.to_le_bytes());
        b.extend((d.len() as u16 / 2).to_le_bytes());
        b.extend(d);
    }
    assert!(b.len() <= 2048, "{}: {} bytes do not fit into the EEPROM", kind.name, b.len());
    b.resize(2048, 0xFF);
    b
}

fn devices() -> impl Iterator<Item = &'static Kind> {
    [&DRIVE, &PAIR, &ROBOT, &ARM, &PALLET, &IO, &PICK].into_iter().chain(crate::cell::SPECS.map(crate::cell::kind))
}

/// The device descriptions (ESI) for CODESYS.
pub fn esi() -> String {
    let devices: String = devices().map(device_esi).collect();
    [include_str!("../assets/esi_head.xml"), &devices, include_str!("../assets/esi_tail.xml")].concat()
}

fn device_esi(kind: &Kind) -> String {
    let profile = "        <Profile>\n          <ProfileNo>402</ProfileNo>\n          <AddInfo>2</AddInfo>\n        </Profile>\n";
    let mut o = include_str!("../assets/esi_device_head.xml")
        .replace("{PRODUCT}", &format!("{:08X}", kind.product))
        .replace("{REVISION}", &format!("{:08X}", kind.revision))
        .replace("{TYPE}", kind.name)
        .replace("{NAME}", kind.title)
        .replace("{PROFILE}", if kind.drive { profile } else { "" });
    let mbx = |start: usize, ctrl: u8, name: &str| {
        format!(
            "        <Sm MinSize=\"{MBX_SIZE}\" MaxSize=\"{MBX_SIZE}\" DefaultSize=\"{MBX_SIZE}\" StartAddress=\"#x{start:04X}\" ControlByte=\"#x{ctrl:02X}\" Enable=\"1\">{name}</Sm>\n"
        )
    };
    let data = |start: usize, size: usize, ctrl: u8, name: &str| {
        format!("        <Sm DefaultSize=\"{size}\" StartAddress=\"#x{start:04X}\" ControlByte=\"#x{ctrl:02X}\" Enable=\"1\">{name}</Sm>\n")
    };
    o += &mbx(MBX_OUT, 0x26, "MBoxOut");
    o += &mbx(MBX_IN, 0x22, "MBoxIn");
    o += &data(PDO_OUT, pdo_bytes(kind.rx), 0x64, "Outputs");
    o += &data(PDO_IN, pdo_bytes(kind.tx), 0x20, "Inputs");
    for (tag, list) in [("RxPdo", kind.rx), ("TxPdo", kind.tx)] {
        for (index, sm, title, entries) in list {
            o += &format!("        <{tag} Fixed=\"0\" Mandatory=\"1\" Sm=\"{sm}\">\n          <Index>#x{index:04X}</Index>\n          <Name>{title}</Name>\n");
            for e in *entries {
                o += &match e.index {
                    0 => format!("          <Entry><Index>#x0</Index><BitLen>{}</BitLen></Entry>\n", e.bits),
                    _ => format!(
                        "          <Entry><Index>#x{:04X}</Index><SubIndex>{}</SubIndex><BitLen>{}</BitLen><Name>{}</Name><DataType>{}</DataType></Entry>\n",
                        e.index,
                        e.sub,
                        e.bits,
                        e.name,
                        e.type_name()
                    ),
                };
            }
            o += &format!("        </{tag}>\n");
        }
    }
    o + &include_str!("../assets/esi_device_tail.xml").replace("{DS402}", if kind.drive { " DS402Channels=\"1\"" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esi_describes_every_device() {
        let esi = esi();
        assert!(esi.contains(&format!("<Id>#x{VENDOR_ID:08X}</Id>")));
        for k in devices() {
            assert_eq!(image(k, 1).len(), 2048);
            assert!(esi.contains(&format!("ProductCode=\"#x{:08X}\" RevisionNo=\"#x{:08X}\">{}<", k.product, k.revision, k.name)));
        }
        assert_eq!(esi.matches("<ProfileNo>402").count(), 1);
        assert!(!esi.contains('{') && esi.trim_end().ends_with("</EtherCATInfo>"));
    }
}
