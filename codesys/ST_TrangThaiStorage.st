(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-ASR. *)
TYPE ST_TrangThaiStorage :
STRUCT
    nRunning  : UINT;  (* 1: đang chạy *)
    nErrorID  : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 quá thời gian khi đẩy thùng *)
    nStepPush : UINT;  (* bước: tay đẩy *)
    nStepBelt : UINT;  (* bước: băng tải *)
    nPushed   : UINT;  (* đã đẩy *)
    nWaits    : UINT;  (* lần chờ *)
END_STRUCT
END_TYPE
