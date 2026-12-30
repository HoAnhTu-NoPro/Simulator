(* Một đường chạy của tay máy. FB_TayMay6Truc điền, FB_DuongTayMay tính từng điểm trên đó. *)
TYPE ST_DuongTayMay :
STRUCT
    bKhop    : BOOL;                        (* chạy khớp, chỉ dùng fKhopDau và fKhopCuoi *)
    bCung    : BOOL;                        (* cung hoặc vòng tròn, ngược lại là đường thẳng *)
    fKhopDau : ARRAY[1..6] OF LREAL;        (* độ *)
    fKhopCuoi : ARRAY[1..6] OF LREAL;
    fDau     : ARRAY[1..3] OF LREAL;        (* đầu dụng cụ khi bắt đầu, mm *)
    fCuoi    : ARRAY[1..3] OF LREAL;
    fTam     : ARRAY[1..3] OF LREAL;        (* tâm cung *)
    fU       : ARRAY[1..3] OF LREAL;        (* hướng từ tâm tới điểm đầu *)
    fW       : ARRAY[1..3] OF LREAL;        (* hướng chạy tại điểm đầu *)
    fR       : LREAL;
    fQuet    : LREAL;                       (* góc quét của cung, rad *)
    fHuong   : ARRAY[1..3, 1..3] OF LREAL;  (* hướng dụng cụ khi bắt đầu: [trục X Y Z của dụng cụ, tọa độ] *)
    fTruc    : ARRAY[1..3] OF LREAL;        (* dụng cụ xoay quanh trục này *)
    fXoay    : LREAL;                       (* góc xoay của cả đường, độ *)
    fTay     : ARRAY[1..6] OF LREAL;        (* cao vai, lệch vai, tay trên, lệch khuỷu, cẳng tay, dụng cụ *)
    fVai     : LREAL;                       (* tư thế giữ suốt đường chạy: 1 hoặc -1 *)
    fKhuyu   : LREAL;
    fCoTay   : LREAL;
END_STRUCT
END_TYPE
