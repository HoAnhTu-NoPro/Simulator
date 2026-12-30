(* Trạng thái robot gửi về AxisSim. Mỗi biến gán vào một kênh "PLC path ...". *)
TYPE ST_TrangThaiRobot :
STRUCT
    bReady   : BOOL;
    bBusy    : BOOL;
    bDone    : BOOL;
    bError   : BOOL;
    nErrorID : UINT;  (* 65001 đích trùng điểm đầu, 65003 ra ngoài hành trình, 65004 trục chưa sẵn sàng,
                         65006 một trục bị dừng hoặc lỗi, 65007 ba điểm thẳng hàng hoặc trùng nhau *)
END_STRUCT
END_TYPE
