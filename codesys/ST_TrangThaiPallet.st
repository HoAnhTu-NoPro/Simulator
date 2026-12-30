(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-PAL. *)
TYPE ST_TrangThaiPallet :
STRUCT
    nRunning    : UINT;  (* 1: đang chạy *)
    nErrorID    : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, quá thời gian: 10 xoay, 20 xếp hàng, 30 thả lớp, 40 pallet *)
    nStepTurn   : UINT;
    nStepRow    : UINT;
    nStepLayer  : UINT;
    nStepPallet : UINT;
    nBags       : UINT;  (* bao trong hàng đang gom *)
    nRows       : UINT;  (* hàng trên cửa lớp *)
    nLayers     : UINT;  (* lớp trên pallet *)
    nPallets    : UINT;  (* pallet đã xong *)
END_STRUCT
END_TYPE
