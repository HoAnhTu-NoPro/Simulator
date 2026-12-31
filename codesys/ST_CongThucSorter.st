(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-WSR. *)
TYPE ST_CongThucSorter :
STRUCT
    fBeltVel  : REAL;  (* Tốc độ và khoảng cách, Tốc độ băng (mm/s) *)
    fGap      : REAL;  (* Tốc độ và khoảng cách, Khoảng cách kiện (mm) *)
    fSteerVel : REAL;  (* Bánh xe xoay, Tốc độ xoay (độ/s) *)
    fSteerAcc : REAL;  (* Bánh xe xoay, Gia tốc xoay (độ/s²) *)
    fAngle    : REAL;  (* Bánh xe xoay, Góc rẽ (độ) *)
END_STRUCT
END_TYPE
