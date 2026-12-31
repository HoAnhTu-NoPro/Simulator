(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-FIL. *)
TYPE ST_TrangThaiFiller :
STRUCT
    nRunning   : UINT;  (* 1: đang chạy *)
    nErrorID   : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 thể tích rót lớn hơn sức chứa của chai. Giảm thể tích hoặc dùng chai cao hơn., 11 có chai đổ ở cửa vào trạm rót. Bấm Nhặt chai đổ rồi chạy lại., 12 chai đã xếp hàng mà không thấy đủ 4 chai dưới vòi. Kiểm tra mắt thần và chai đổ., 13 mất chai dưới vòi khi vòi đang hạ. Mẻ này bị bỏ., 14 áp suất bơm cao: có vòi rót bị tắc. Thông vòi rồi chạy lại., 15 quá thời gian ở trạm rót, 16 quá thời gian ở bơm: van hoặc pít tông không tới vị trí, 17 thùng chứa cạn mà nước cấp không vào, 18 chiều cao chai đã đổi khi trong máy còn chai cũ. Hãy dọn máy., 20 hết nắp trong máng, 21 quá thời gian ở trạm đóng nắp, 22 ba chai liên tiếp không siết đủ lực, 30 chai rời trạm đóng nắp mà không tới trạm kiểm tra, 31 quá thời gian ở trạm kiểm tra, 32 năm chai liên tiếp bị loại do cân. Kiểm tra công thức và vòi rót. *)
    nStepFill  : UINT;  (* bước: trạm rót *)
    nStepPump  : UINT;  (* bước: bơm *)
    nStepCap   : UINT;  (* bước: trạm đóng nắp *)
    nStepCheck : UINT;  (* bước: trạm kiểm tra *)
    nFilled    : UINT;  (* đã rót *)
    nCapped    : UINT;  (* đã siết nắp *)
    nGood      : UINT;  (* chai đạt *)
    nBadWeight : UINT;  (* loại do cân *)
    nBadCap    : UINT;  (* loại do nắp *)
END_STRUCT
END_TYPE
