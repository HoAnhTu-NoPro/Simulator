(* Tín hiệu ra của máy kho tự động AS/RS. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaStorage :
STRUCT
    bFeedBelt  : BOOL;  (* IO_Nhap, DO 1: Băng nhập 1 *)
    bPickBelt  : BOOL;  (* IO_Nhap, DO 2: Băng nhập 2 (điểm lấy) *)
    bDropBelt  : BOOL;  (* IO_Xuat, DO 1: Băng xuất 1 (chỗ đặt) *)
    bExitBelt  : BOOL;  (* IO_Xuat, DO 2: Băng xuất 2 *)
    bBeacon    : BOOL;  (* IO_Cau, DO 1: Đèn báo cẩu chạy *)
    bLampGreen : BOOL;  (* AXISSIM-ASR: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-ASR: Đèn đỏ *)
END_STRUCT
END_TYPE
