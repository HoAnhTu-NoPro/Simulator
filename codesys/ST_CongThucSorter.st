(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-WSR. *)
TYPE ST_CongThucSorter :
STRUCT
    fPushVel : REAL;  (* Tốc độ, Tốc độ đẩy (mm/s) *)
    fPushAcc : REAL;  (* Tốc độ, Gia tốc đẩy (mm/s²) *)
    fPushTo  : REAL;  (* Vị trí, Điểm đẩy tới (mm) *)
END_STRUCT
END_TYPE
