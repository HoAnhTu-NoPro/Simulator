(* Công thức đặt trong cửa sổ AxisSim. Mỗi biến gán vào một kênh "Recipe ..." của slave AXISSIM-PNP.
   Các điểm là vị trí của ba trục, tính bằng mm. *)
TYPE ST_CongThucPick :
STRUCT
    fColumns    : REAL;  (* số cột của khay *)
    fRows       : REAL;  (* số hàng của khay *)
    fPitchX     : REAL;  (* mm, bước giữa hai cột *)
    fPitchY     : REAL;  (* mm, bước giữa hai hàng *)
    fPickX      : REAL;  (* điểm gắp *)
    fPickY      : REAL;
    fPickZ      : REAL;
    fPlaceX     : REAL;  (* ô khay đầu tiên *)
    fPlaceY     : REAL;
    fPlaceZ     : REAL;
    fRejectX    : REAL;  (* thùng phôi lỗi *)
    fRejectY    : REAL;
    fSafeZ      : REAL;  (* độ cao an toàn khi chạy ngang *)
    fVacuumTime : REAL;  (* s, thời gian hút ít nhất *)
    fXyVel      : REAL;  (* mm/s *)
    fXyAcc      : REAL;  (* mm/s2 *)
    fZVel       : REAL;  (* mm/s *)
    fZAcc       : REAL;  (* mm/s2 *)
END_STRUCT
END_TYPE
