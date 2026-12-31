(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-WRP. *)
TYPE ST_TrangThaiWrapper :
STRUCT
    nRunning  : UINT;  (* 1: đang chạy *)
    nErrorID  : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 11 tải quá cao, hãy sửa tải ở băng vào, 12 tải xếp lệch, hãy sửa tải ở băng vào, 13 khe giữa băng vào và bàn xoay bị che khi không nạp pallet, 20 quá thời gian khi đưa pallet vào bàn xoay, 21 pallet không nằm gọn trên bàn xoay, 22 bàn xoay không ở góc nhận pallet, 23 quá thời gian khi các trục về vị trí chờ, 30 tấm ép không chạm tải, 31 mắt thần của tấm ép không thấy tải, 40 màng bị đứt, hãy xâu lại màng, 41 kẹp không giữ được màng, hãy xâu lại màng, 42 cuộn màng sắp hết hoặc đã hết, hãy thay cuộn màng, 43 công thức cần nhiều vòng hơn hành trình của bàn xoay, 44 mắt thần đỉnh tải báo sai so với tấm ép, 45 trục đứng yên quá lâu khi đang quấn, 50 kẹp màng không đóng hoặc không mở, 51 dây cắt màng không nóng, 52 tay cắt hoặc tay gạt không tới vị trí, 60 quá thời gian khi đưa pallet ra, 61 ba pallet liên tiếp quấn không đạt *)
    nStepFeed : UINT;  (* bước: băng vào *)
    nStepWrap : UINT;  (* bước: bàn xoay và quấn màng *)
    nStepOut  : UINT;  (* bước: băng ra *)
    nGood     : UINT;  (* pallet đạt *)
    nBad      : UINT;  (* pallet không đạt *)
    nBreaks   : UINT;  (* lần đứt màng *)
    nTurns    : UINT;  (* vòng quấn *)
    nHeight   : UINT;  (* cao tải (mm) *)
END_STRUCT
END_TYPE
