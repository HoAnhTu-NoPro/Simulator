(* Tín hiệu vào của máy pick and place. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoPick :
STRUCT
    bStart         : BOOL;  (* AXISSIM-PNP: Nút Chạy *)
    bStop          : BOOL;  (* AXISSIM-PNP: Nút Dừng *)
    bReset         : BOOL;  (* AXISSIM-PNP: Nút Xóa lỗi *)
    bEstopOk       : BOOL;  (* AXISSIM-PNP: Dừng khẩn cấp đã nhả *)
    bMachineOk     : BOOL;  (* AXISSIM-PNP: Máy không va chạm *)
    bPartAtPick    : BOOL;  (* IO_Gap, DI 1: Phôi tại điểm gắp *)
    bPartBad       : BOOL;  (* IO_Gap, DI 2: Phôi lỗi *)
    bVacuumOk      : BOOL;  (* IO_Gap, DI 3: Đã hút được phôi *)
    bTrayAtPlace   : BOOL;  (* IO_Khay, DI 1: Khay tại điểm đặt *)
    bTrayOut       : BOOL;  (* IO_Khay, DI 2: Khay đang ra *)
    bStopperUp     : BOOL;  (* IO_Khay, DI 3: Chặn khay ở trên *)
    bStopperDown   : BOOL;  (* IO_Khay, DI 4: Chặn khay ở dưới *)
    bClampOpen     : BOOL;  (* IO_Khay, DI 5: Kẹp khay đã mở *)
    bClampClosed   : BOOL;  (* IO_Khay, DI 6: Kẹp khay đã kẹp *)
END_STRUCT
END_TYPE
