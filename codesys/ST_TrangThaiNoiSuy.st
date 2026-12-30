(* Trạng thái nội suy gửi về AxisSim. Mỗi biến gán vào một kênh "PLC path ...". *)
TYPE ST_TrangThaiNoiSuy :
STRUCT
    bReady   : BOOL;
    bBusy    : BOOL;
    bDone    : BOOL;
    bError   : BOOL;
    nErrorID : UINT;  (* 65001 đích trùng điểm đầu, 65002 bán kính quá nhỏ, 65003 ra ngoài hành trình,
                         65004 trục chưa sẵn sàng, 65005 chọn trục sai, 65006 một trục bị dừng hoặc lỗi *)
END_STRUCT
END_TYPE
