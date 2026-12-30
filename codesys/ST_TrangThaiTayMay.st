(* Trạng thái tay máy gửi về AxisSim. Mỗi biến gán vào một kênh "PLC path ...". *)
TYPE ST_TrangThaiTayMay :
STRUCT
    bReady   : BOOL;
    bBusy    : BOOL;
    bDone    : BOOL;
    bError   : BOOL;
    nErrorID : UINT;  (* 65001 đích trùng điểm đầu, 65003 khớp vượt giới hạn, 65004 khớp chưa sẵn sàng,
                         65006 một khớp bị dừng hoặc lỗi, 65007 ba điểm thẳng hàng hoặc trùng nhau,
                         65008 ngoài tầm với, 65009 đi qua điểm kỳ dị *)
END_STRUCT
END_TYPE
