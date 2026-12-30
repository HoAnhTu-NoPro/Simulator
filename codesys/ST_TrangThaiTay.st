(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ...". *)
TYPE ST_TrangThaiTay :
STRUCT
    bPowered : BOOL;
    bBusy    : BOOL;
    bDone    : BOOL;
    bHomed   : BOOL;
    bError   : BOOL;
    nErrorID : UINT;
END_STRUCT
END_TYPE
