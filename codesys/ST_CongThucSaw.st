(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-SAW. *)
TYPE ST_CongThucSaw :
STRUCT
    fLineVel    : REAL;  (* Ống, Tốc độ tuyến (mm/s) *)
    fLength     : REAL;  (* Ống, Chiều dài cắt (mm) *)
    fPipeDia    : REAL;  (* Ống, Đường kính ống (mm) *)
    fBundleSize : REAL;  (* Ống, Số ống một bó *)
    fCutFeed    : REAL;  (* Cưa, Tốc độ ăn lưỡi (mm/s) *)
    fSyncAcc    : REAL;  (* Cưa, Gia tốc đồng bộ (mm/s²) *)
    fReturnVel  : REAL;  (* Cưa, Tốc độ chạy về (mm/s) *)
    fReturnAcc  : REAL;  (* Cưa, Gia tốc chạy về (mm/s²) *)
    fTrim       : REAL;  (* Cưa, Bù chiều dài (mm) *)
    fDelayComp  : REAL;  (* Cưa, Tự bù trễ (1: có) *)
    fTableVel   : REAL;  (* Bàn ra, Tốc độ bàn lăn (mm/s) *)
END_STRUCT
END_TYPE
