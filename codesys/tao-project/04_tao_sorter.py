# -*- coding: utf-8 -*-
# Tao project AxisSimSorter: PLC, EtherCAT master, 3 slave truc, tu dieu khien AXISSIM-WSR, 4 module AXISSIM-IO16, 3 truc SoftMotion.
# Project nam canh thu muc codesys. Chay 01_cai_esi.py truoc.
from __future__ import print_function
import codecs
import os
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ST = os.path.dirname(HERE)
PRJ = os.path.join(os.path.dirname(ST), "AxisSimSorter.project")
AXES = ["Xoay1", "Xoay2", "Xoay3"]
CH = {}
for n, f in (("power", "bPower"), ("stop", "bStop"), ("jog negative", "bJogNeg"), ("jog positive", "bJogPos"),
             ("move", "bMove"), ("shuttle", "bShuttle"), ("home", "bHome"), ("reset", "bReset"),
             ("velocity (mm/s)", "fVelocity"), ("acceleration (mm/s2)", "fAcceleration"),
             ("target position (mm)", "fTarget"), ("point A (mm)", "fPointA"), ("point B (mm)", "fPointB"),
             ("dwell time (s)", "fDwell"), ("lower limit (mm)", "fLowerLimit"), ("upper limit (mm)", "fUpperLimit")):
    CH["Panel " + n] = ("stLenh", f)
for n, f in (("powered", "bPowered"), ("busy", "bBusy"), ("done", "bDone"), ("homed", "bHomed"), ("error", "bError"),
             ("error ID", "nErrorID")):
    CH["PLC " + n] = ("stTrangThai", f)

PANEL = {
    "DI button start": "stVao.bStart",
    "DI button stop": "stVao.bStop",
    "DI button reset": "stVao.bReset",
    "DI emergency stop OK": "stVao.bEstopOk",
    "DI machine OK": "stVao.bMachineOk",
    "Recipe belt velocity (mm/s)": "stCongThuc.fBeltVel",
    "Recipe parcel gap (mm)": "stCongThuc.fGap",
    "Recipe steering velocity (deg/s)": "stCongThuc.fSteerVel",
    "Recipe steering acceleration (deg/s2)": "stCongThuc.fSteerAcc",
    "Recipe steering angle (deg)": "stCongThuc.fAngle",
    "DO lamp green": "stRa.bLampGreen",
    "DO lamp red": "stRa.bLampRed",
    "PLC running": "stTrangThai.nRunning",
    "PLC error ID": "stTrangThai.nErrorID",
    "PLC step infeed": "stTrangThai.nStepInfeed",
    "PLC step bed 1": "stTrangThai.nStepBed1",
    "PLC step bed 2": "stTrangThai.nStepBed2",
    "PLC step bed 3": "stTrangThai.nStepBed3",
    "PLC sorted": "stTrangThai.nSorted",
    "PLC missorted": "stTrangThai.nMissorted",
    "PLC not read": "stTrangThai.nUnread",
    "PLC refused by a full chute": "stTrangThai.nRefused",
    "PLC lost": "stTrangThai.nLost",
    "PLC unknown": "stTrangThai.nUnknown",
}
IO = [
    ("IO_Nap", {
        "DI 1": "stVao.bEyeMeter",
        "DI 2": "stVao.bEyeScan",
        "DI 3": "stVao.bPulse",
        "DI 4": "stVao.bReadDone",
        "DI 5": "stVao.bNoRead",
        "DI 6": "stVao.bAddress1",
        "DI 7": "stVao.bAddress2",
        "DI 8": "stVao.bAddress4",
        "DO 1": "stRa.bFeedBelt",
        "DO 2": "stRa.bMeterBelt",
        "DO 3": "stRa.bMainBelt",
        "DO 4": "stRa.bScan",
    }),
    ("IO_Tram1", {
        "DI 1": "stVao.bEyeBed1",
        "DI 2": "stVao.bInLeft1",
        "DI 3": "stVao.bInRight1",
        "DI 4": "stVao.bFullLeft1",
        "DI 5": "stVao.bFullRight1",
        "DO 1": "stRa.bWheels1",
        "DO 2": "stRa.bLampLeft1",
        "DO 3": "stRa.bLampRight1",
    }),
    ("IO_Tram2", {
        "DI 1": "stVao.bEyeBed2",
        "DI 2": "stVao.bInLeft2",
        "DI 3": "stVao.bInRight2",
        "DI 4": "stVao.bFullLeft2",
        "DI 5": "stVao.bFullRight2",
        "DO 1": "stRa.bWheels2",
        "DO 2": "stRa.bLampLeft2",
        "DO 3": "stRa.bLampRight2",
    }),
    ("IO_Tram3", {
        "DI 1": "stVao.bEyeBed3",
        "DI 2": "stVao.bInLeft3",
        "DI 3": "stVao.bInRight3",
        "DI 4": "stVao.bFullLeft3",
        "DI 5": "stVao.bFullRight3",
        "DI 6": "stVao.bEyeEnd",
        "DI 7": "stVao.bFullEnd",
        "DO 1": "stRa.bWheels3",
        "DO 2": "stRa.bLampLeft3",
        "DO 3": "stRa.bLampRight3",
        "DO 4": "stRa.bLampEnd",
    }),
]


def st(name):
    """Phan khai bao va phan lenh cua mot khoi."""
    def read(f):
        return codecs.open(os.path.join(ST, f), "r", "utf-8-sig").read().replace("\r\n", "\n")
    if os.path.exists(os.path.join(ST, name + ".decl.st")):
        return read(name + ".decl.st"), read(name + ".impl.st")
    text = read(name + ".st")
    mark = u"(* ===== PH\u1ea6N L\u1ec6NH ===== *)\n"
    if mark in text:
        d, b = text.split(mark)
        return d.replace(u"(* ===== PH\u1ea6N KHAI B\u00c1O ===== *)\n", ""), b
    return text, ""


def setp(ps, pid, v):
    p = [q for q in ps if q.id == pid][0]
    old = p.value
    p.value = v
    print("SET", p.id, p.name, old, "->", p.value)


def tree(o, n=0):
    extra = ""
    if o.is_device:
        i = o.get_device_identification()
        extra = " <%s %s %s>" % (i.type, i.id, i.version)
    print("TREE", "  " * n + o.get_name(), extra)
    for c in o.get_children(False):
        tree(c, n + 1)


def add_cia402_connector(prj, s):
    """Lam dung viec cua lenh menu 'Add SoftMotion CiA402 Axis' (khong co API script cong khai)."""
    import System
    from System.Reflection import BindingFlags as B
    F = B.Public | B.NonPublic | B.Instance | B.Static | B.FlattenHierarchy
    asm = dict((a.GetName().Name, a) for a in System.AppDomain.CurrentDomain.GetAssemblies())
    ed = asm["DeviceEditorSoftMotion.plugin"]
    env = asm["ScriptDriverSoftMotion.plugin"].GetType("_3S.CoDeSys.ScriptDriverSoftMotion.APEnvironment")
    mgr = env.GetProperty("ObjectMgr", F).GetValue(None, None)
    ch = ed.GetType("_3S.CoDeSys.DeviceEditorSoftMotion.CH")
    cmdt = ed.GetType("_3S.CoDeSys.DeviceEditorSoftMotion.AddCiA402Connector")
    cmd = System.Activator.CreateInstance(cmdt, True)
    dtype = s.get_device_identification().type
    xml = cmdt.GetMethod("CreateConnector", F).Invoke(cmd, System.Array[System.Object]([dtype, 0]))
    meta = mgr.GetObjectToRead(prj.handle, s.guid)
    r = ch.GetMethod("AddConnector", F).Invoke(None, System.Array[System.Object]([meta.Object, xml, 0]))
    print("ADDCONNECTOR", s.get_name(), r)



try:
    if os.path.exists(PRJ):
        raise Exception("project da ton tai: " + PRJ)
    slave = [d.device_id for d in device_repository.get_all_devices() if d.device_id.id.upper() == "E000402_0004020100020000"][0]
    print("SLAVE", slave.type, slave.id, slave.version)
    prj = projects.create(PRJ, True)
    prj.add("Device", 4096, "0000 0004", "3.5.19.50")
    dev = prj.find("Device")[0]
    dev.add("EtherCAT_Master_SoftMotion", 64, "0000 1002", "4.6.0.0")
    m = prj.find("EtherCAT_Master_SoftMotion", True)[0]
    for a in AXES:
        m.add("AxisSim_" + a, slave)
        s = prj.find("AxisSim_" + a, True)[0]
        add_cia402_connector(prj, s)
        print("SLAVE CHILDREN", [c.get_name() for c in s.get_children(False)])
        s.get_children(False)[0].rename("Truc_" + a)
    device = lambda code: [d.device_id for d in device_repository.get_all_devices() if d.device_id.id.upper() == "E000402_" + code][0]
    m.add("AxisSim_Tu", device("0004020800010000"))
    for name, _ in IO:
        m.add(name, device("0004020600010000"))
    tree(dev)
    # card Microsoft KM-TEST Loopback Adapter, MAC mac dinh 02-00-4C-4F-4F-50; card khac thi chon lai trong EtherCAT master
    mp = [c for c in m.connectors if c.connector_id == 2][0].host_parameters
    setp(mp, 1073741829, "512")          # 16#0200
    setp(mp, 1073741830, "1280266064")   # 16#4C4F4F50
    # truc: Finite, 10000 xung = 1 mm (hoac 1 do)
    for a in AXES:
        ax = prj.find("Truc_" + a, True)[0]
        ps = [p for c in ax.connectors for p in c.host_parameters] + list(ax.device_parameters)
        want = {1060: "1", 5000: "10000", 5001: "1", 5002: "1", 5003: "1", 5004: "1", 5005: "1",
                1051: "10000", 1052: "1"}
        for p in ps:
            if p.id in want:
                old = p.value
                p.value = want[p.id]
                print("SET", ax.get_name(), p.id, p.name, old, "->", p.value)
    # ma PLC
    app = prj.find("Application", True)[0]
    # thu vien Standard (TON, R_TRIG)
    lm = [o for o in app.get_children(False) if o.is_libman][0]
    print("LIBS BEFORE", [r.name for r in lm.references])
    lm.add_placeholder("Standard", "Standard, * (System)")
    print("LIBS AFTER", [r.name for r in lm.references])
    app.create_dut("ST_LenhTay").textual_declaration.replace(st("ST_LenhTay")[0])
    app.create_dut("ST_TrangThaiTay").textual_declaration.replace(st("ST_TrangThaiTay")[0])
    for nm in ("ST_VaoSorter", "ST_RaSorter", "ST_CongThucSorter", "ST_TrangThaiSorter"):
        app.create_dut(nm).textual_declaration.replace(st(nm)[0])
    app.create_gvl("GVL_Sorter").textual_declaration.replace(st("GVL_Sorter")[0])
    for nm, ty in (("FB_TrucTay", PouType.FunctionBlock), ("FB_Sorter", PouType.FunctionBlock), ("PLC_SORTER", PouType.Program)):
        d, b = st(nm)
        pou = app.create_pou(nm, ty)
        pou.textual_declaration.replace(d)
        pou.textual_implementation.replace(b)
    # gan kenh vao bien
    axis = lambda a: dict((n, "%s%s.%s" % (v, a, f)) for n, (v, f) in CH.items())
    for name, ch in [("AxisSim_" + a, axis(a)) for a in AXES] + [("AxisSim_Tu", PANEL)] + IO:
        left = dict(ch)
        for c in prj.find(name, True)[0].connectors:
            for p in c.host_parameters:
                if p.name in left:
                    p.io_mapping.variable = "Application.GVL_Sorter." + left.pop(p.name)
        print("MAPPED", name, len(ch) - len(left), "missing", sorted(left))
    task = prj.find("EtherCAT_Task", True)[0]
    print("TASK", task.kind_of_task, task.interval, task.interval_unit, "prio", task.priority, "wd", task.watchdog.enabled)
    task.pous.add("PLC_SORTER")
    print("TASK", task.interval, task.interval_unit, [task.pous[k] for k in range(len(task.pous))])
    prj.save()
    for cat in system.get_message_categories(False):
        system.clear_messages(cat)
    app.build()
    app.generate_code()
    n = {}
    for cat in system.get_message_categories(True):
        for x in system.get_message_objects(cat):
            sv = str(x.severity)
            n[sv] = n.get(sv, 0) + 1
            if "Error" in sv or "Warning" in sv or "errors" in (x.text or "") or "compile" in (x.text or "").lower():
                obj = x.object.get_name() if x.object else ""
                print("BUILD", sv, x.prefix, x.number, obj, x.position_text, x.text)
    print("BUILD COUNTS", n)
    prj.save()
    print("RESULT OK")
except Exception:
    traceback.print_exc()
    print("RESULT EXCEPTION")
