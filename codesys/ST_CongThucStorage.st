(* Cài đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-ASR. *)
TYPE ST_CongThucStorage :
STRUCT
    fTargetA  : REAL;  (* Tồn kho giữ lại, Loại A (đỏ) (thùng) *)
    fTargetB  : REAL;  (* Tồn kho giữ lại, Loại B (lục) (thùng) *)
    fTargetC  : REAL;  (* Tồn kho giữ lại, Loại C (lam) (thùng) *)
    fXVel     : REAL;  (* Tốc độ, Tốc độ X (mm/s) *)
    fXAcc     : REAL;  (* Tốc độ, Gia tốc X (mm/s²) *)
    fZVel     : REAL;  (* Tốc độ, Tốc độ Z (mm/s) *)
    fZAcc     : REAL;  (* Tốc độ, Gia tốc Z (mm/s²) *)
    fForkVel  : REAL;  (* Tốc độ, Tốc độ càng (mm/s) *)
    fForkAcc  : REAL;  (* Tốc độ, Gia tốc càng (mm/s²) *)
    fFirstX   : REAL;  (* Vị trí ô, X của cột 1 (mm) *)
    fPitchX   : REAL;  (* Vị trí ô, Bước cột (mm) *)
    fFirstZ   : REAL;  (* Vị trí ô, Z đáy thùng tầng 1 (mm) *)
    fPitchZ   : REAL;  (* Vị trí ô, Bước tầng (mm) *)
    fStationZ : REAL;  (* Vị trí ô, Z đáy thùng trên băng (mm) *)
    fReach    : REAL;  (* Vị trí ô, Tầm thò của càng (mm) *)
END_STRUCT
END_TYPE
