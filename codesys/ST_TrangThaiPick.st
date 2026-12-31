(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-PNP. *)
TYPE ST_TrangThaiPick :
STRUCT
    nRunning   : UINT;  (* 1: đang chạy *)
    nErrorID   : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 không hút được phôi, quá thời gian: 20 đầu gắp, 30 khay *)
    nStepHead  : UINT;
    nStepTray  : UINT;
    nPlaced    : UINT;  (* phôi trong khay đang xếp *)
    nGood      : UINT;  (* phôi tốt đã đặt *)
    nRejected  : UINT;  (* phôi lỗi đã bỏ *)
    nTrays     : UINT;  (* khay đã xong *)
END_STRUCT
END_TYPE
