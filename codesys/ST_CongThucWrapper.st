(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-WRP. *)
TYPE ST_CongThucWrapper :
STRUCT
    fFootWraps   : REAL;  (* Quấn màng, Số vòng chân (vòng) *)
    fTopWraps    : REAL;  (* Quấn màng, Số vòng đỉnh (vòng) *)
    fOverlap     : REAL;  (* Quấn màng, Chồng mép (%) *)
    fOver        : REAL;  (* Quấn màng, Phủ qua đỉnh (mm) *)
    fFoot        : REAL;  (* Quấn màng, Cao độ chân (mm) *)
    fRpm         : REAL;  (* Tốc độ, Tốc độ quấn (vòng/phút) *)
    fTableAcc    : REAL;  (* Tốc độ, Gia tốc bàn xoay (°/s²) *)
    fCarriageVel : REAL;  (* Tốc độ, Tốc độ cụm màng (mm/s) *)
    fPressVel    : REAL;  (* Tốc độ, Tốc độ tấm ép (mm/s) *)
    fPressSlow   : REAL;  (* Tốc độ, Tốc độ chạm tải (mm/s) *)
    fPressAcc    : REAL;  (* Tốc độ, Gia tốc tấm ép (mm/s²) *)
END_STRUCT
END_TYPE
