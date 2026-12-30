(* Góc 6 khớp tại một điểm trên đường chạy (động học nghịch) *)
FUNCTION_BLOCK FB_DuongTayMay
VAR_IN_OUT
    stDuong : ST_DuongTayMay;
    fKhop   : ARRAY[1..6] OF LREAL;         (* vào: góc của điểm trước; ra: góc của điểm này *)
END_VAR
VAR_INPUT
    fPhan   : LREAL;                        (* 0 là đầu đường, 1 là cuối đường *)
END_VAR
VAR_OUTPUT
    nLoi    : UINT;
END_VAR
VAR
    fDau    : ARRAY[1..3] OF LREAL;         (* đầu dụng cụ *)
    fHuong  : ARRAY[1..3, 1..3] OF LREAL;   (* hướng dụng cụ *)
    fCoTay  : ARRAY[1..3] OF LREAL;         (* tâm cổ tay *)
    fMoi    : ARRAY[1..6] OF LREAL;
    fX      : ARRAY[1..3] OF LREAL;         (* các trục của cẳng tay *)
    fY      : ARRAY[1..3] OF LREAL;
    fZ      : ARRAY[1..3] OF LREAL;
    fS, fC  : LREAL;
    fDoc    : LREAL;
    fVuon   : LREAL;                        (* cổ tay cách trục J1 *)
    fNgang  : LREAL;                        (* cổ tay nhìn từ vai *)
    fCao    : LREAL;
    fDuoi   : LREAL;                        (* khuỷu tới cổ tay *)
    fGap    : LREAL;                        (* góc gập khuỷu, độ *)
    fTruoc  : LREAL;                        (* hướng dụng cụ nhìn từ cẳng tay *)
    fBen    : LREAL;
    fLen    : LREAL;
    fNgang2 : LREAL;
    fDoc2   : LREAL;
    fLech   : LREAL;
    i, j    : INT;
END_VAR
VAR CONSTANT
    RAD     : LREAL := 0.0174532925199433;
    DO_RAD  : LREAL := 57.2957795130823;
END_VAR
