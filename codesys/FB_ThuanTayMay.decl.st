(* Động học thuận: từ góc 6 khớp ra vị trí, hướng của đầu dụng cụ và tư thế tay.
   Khi mọi khớp ở 0 độ: tay trên thẳng đứng, cẳng tay và dụng cụ chỉ ra trước theo X.
   J2, J3, J5 dương là ngả về trước và cúi xuống. *)
FUNCTION_BLOCK FB_ThuanTayMay
VAR_INPUT
    fTay   : ARRAY[1..6] OF LREAL;          (* cao vai, lệch vai, tay trên, lệch khuỷu, cẳng tay, dụng cụ *)
    fKhop  : ARRAY[1..6] OF LREAL;          (* độ *)
END_VAR
VAR_OUTPUT
    fDau   : ARRAY[1..3] OF LREAL;          (* X, Y, Z của đầu dụng cụ, mm *)
    fHuong : ARRAY[1..3, 1..3] OF LREAL;    (* [trục X Y Z của dụng cụ, tọa độ] *)
    fVai   : LREAL;                         (* 1 hoặc -1 *)
    fKhuyu : LREAL;
    fCoTay : LREAL;
END_VAR
VAR
    fS     : ARRAY[1..6] OF LREAL;
    fC     : ARRAY[1..6] OF LREAL;
    fST    : LREAL;                         (* sin và cos của J2 + J3 *)
    fCT    : LREAL;
    fNgang : LREAL;                         (* cổ tay: tầm vươn và chiều cao *)
    fCao   : LREAL;
    fX     : ARRAY[1..3] OF LREAL;          (* các trục của cẳng tay *)
    fY     : ARRAY[1..3] OF LREAL;
    fZ     : ARRAY[1..3] OF LREAL;
    i      : INT;
END_VAR
VAR CONSTANT
    RAD    : LREAL := 0.0174532925199433;
END_VAR
