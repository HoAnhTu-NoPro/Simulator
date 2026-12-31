(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-ASR. *)
TYPE ST_TrangThaiStorage :
STRUCT
    nRunning     : UINT;  (* 1: đang chạy *)
    nErrorID     : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 cẩu đứng yên mà không tới được vị trí cần tới, 12 vị trí cột hoặc tầng trong cài đặt vượt hành trình của trục, 20 càng chưa ở giữa hoặc hỏng cảm biến càng ở giữa, 21 càng đã thò ra mà cảm biến vẫn báo càng ở giữa, 22 cẩu không đứng đúng ô. Xem lại vị trí cột và tầng trong cài đặt., 23 đã nâng mà không thấy thùng trên càng. Bấm Xóa lỗi rồi Chạy, cẩu hạ lại và làm lại., 24 càng phải trống mà cảm biến vẫn báo có thùng, 25 mất tín hiệu thùng trên càng khi đang mang thùng, 26 thùng hoặc càng nhô ra khỏi bàn nâng. Bấm Chỉnh thùng trên càng rồi Xóa lỗi., 27 mắt thần dò ô không thấy tấm thử, 28 mắt thần dò ô vẫn báo có thùng ở chỗ trống, 30 thùng không tới điểm lấy: kẹt băng nhập hoặc hỏng mắt thần, 31 đã lấy thùng đi mà mắt thần điểm lấy vẫn báo có thùng, 40 băng xuất đầy quá lâu, không ai lấy thùng, 41 thùng không rời chỗ đặt: kẹt băng xuất hoặc hỏng mắt thần, 42 đã đặt thùng lên băng xuất mà mắt thần không thấy *)
    nStepCrane   : UINT;  (* bước: cẩu *)
    nStepJob     : UINT;  (* bước: lệnh *)
    nStepInfeed  : UINT;  (* bước: băng nhập *)
    nStepOutfeed : UINT;  (* bước: băng xuất *)
    nStored      : UINT;  (* đã cất *)
    nRetrieved   : UINT;  (* đã xuất *)
    nStock       : UINT;  (* đang tồn *)
    nDoubles     : UINT;  (* chuyến kép *)
    nReturned    : UINT;  (* thùng lạ đã đưa ra *)
    nMismatches  : UINT;  (* sai lệch *)
END_STRUCT
END_TYPE
