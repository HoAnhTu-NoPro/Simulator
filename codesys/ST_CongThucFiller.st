(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-FIL. *)
TYPE ST_CongThucFiller :
STRUCT
    fVolume    : REAL;  (* Sản phẩm, Thể tích rót (ml) *)
    fBottleH   : REAL;  (* Sản phẩm, Chiều cao chai (mm) *)
    fTrim      : REAL;  (* Sản phẩm, Hiệu chỉnh bơm (%) *)
    fDipGap    : REAL;  (* Sản phẩm, Khe vòi với đáy chai (mm) *)
    fFillFlow  : REAL;  (* Tốc độ, Lưu lượng rót mỗi vòi (ml/s) *)
    fSuckFlow  : REAL;  (* Tốc độ, Lưu lượng hút mỗi pít tông (ml/s) *)
    fPumpAcc   : REAL;  (* Tốc độ, Gia tốc bơm (mm/s²) *)
    fNozzleVel : REAL;  (* Tốc độ, Tốc độ vòi rót (mm/s) *)
    fNozzleAcc : REAL;  (* Tốc độ, Gia tốc vòi rót (mm/s²) *)
    fHeadVel   : REAL;  (* Tốc độ, Tốc độ đầu siết (mm/s) *)
    fHeadAcc   : REAL;  (* Tốc độ, Gia tốc đầu siết (mm/s²) *)
    fBeltVel   : REAL;  (* Tốc độ, Tốc độ băng rót (mm/s) *)
    fLineVel   : REAL;  (* Tốc độ, Tốc độ băng đóng nắp (mm/s) *)
END_STRUCT
END_TYPE
