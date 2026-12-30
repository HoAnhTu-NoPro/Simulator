(* Tín hiệu ra của palletizer. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaPallet :
STRUCT
    bBagRequest    : BOOL;  (* IO_CapBao, DO 1: Xin cấp bao *)
    bInfeedBelt    : BOOL;  (* IO_CapBao, DO 2: Băng tải nghiêng *)
    bPressBelt     : BOOL;  (* IO_CapBao, DO 3: Băng ép bao *)
    bTurnBelt      : BOOL;  (* IO_CapBao, DO 4: Băng xoay bao *)
    bRowBelt       : BOOL;  (* IO_XepLop, DO 1: Băng xếp hàng *)
    bClampClose    : BOOL;  (* IO_CapBao, DO 5: Đóng kẹp xoay *)
    bPusherDown    : BOOL;  (* IO_XepLop, DO 2: Hạ tấm đẩy *)
    bSqueezeClose  : BOOL;  (* IO_XepLop, DO 3: Ép vuông lớp bao *)
    bPressDown     : BOOL;  (* IO_XepLop, DO 4: Hạ tấm nén *)
    bPlateOpen     : BOOL;  (* IO_XepLop, DO 5: Mở cửa lớp *)
    bPalletRelease : BOOL;  (* IO_Pallet, DO 1: Nhả pallet khỏi kho *)
    bPalletBelt    : BOOL;  (* IO_Pallet, DO 2: Băng cấp pallet *)
    bHoistRollers  : BOOL;  (* IO_Pallet, DO 3: Con lăn bàn nâng *)
    bOutfeed       : BOOL;  (* IO_Pallet, DO 4: Băng ra pallet *)
    bLampGreen     : BOOL;  (* AXISSIM-PAL: Đèn xanh *)
    bLampRed       : BOOL;  (* AXISSIM-PAL: Đèn đỏ *)
END_STRUCT
END_TYPE
