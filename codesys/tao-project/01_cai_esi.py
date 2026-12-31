# -*- coding: utf-8 -*-
# Cai AxisSim.xml (nam cung thu muc voi axissim.exe) vao Device Repository.
from __future__ import print_function
import os
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
ESI = os.path.join(HERE, "..", "..", "AxisSim.xml")
for d in ("bo-cai", "dist"):
    if not os.path.exists(ESI):
        ESI = os.path.join(HERE, "..", "..", d, "AxisSim.xml")
ESI = os.path.abspath(ESI)
ETHERCAT_CONVERTER = Guid("{3992C588-7BDB-4A7C-908D-F444808D8CD2}")
WANTED = ("0004020100020000", "0004020500010000", "0004020600010000", "0004020700010000",
          "0004020800010000", "0004020900010000", "0004020A00010000", "0004020B00010000", "0004020C00010000")


def missing():
    have = [str(d.device_id.id).upper() for d in device_repository.get_all_devices()]
    return [w for w in WANTED if "E000402_" + w not in have]


try:
    print("MISSING", missing())
    if missing():
        source = [s for s in device_repository.sources if s.name == "System Repository" or "ProgramData" in str(s.location_url)][0]
        print("IMPORT", ESI, "->", source.name)
        device_repository.import_device(ESI, source, ETHERCAT_CONVERTER)
    print("RESULT", "NOT FOUND" if missing() else "OK", missing())
except Exception:
    traceback.print_exc()
    print("RESULT EXCEPTION")
for cat in system.get_message_categories(True):
    for m in system.get_message_objects(cat):
        print("MSG", m.severity, m.prefix, m.number, m.text)
