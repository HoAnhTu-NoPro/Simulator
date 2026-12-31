(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-SAW. *)
TYPE ST_TrangThaiSaw :
STRUCT
    nRunning    : UINT;  (* 1: đang chạy *)
    nErrorID    : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 hành trình bàn cưa không đủ. Giảm tốc độ tuyến, hoặc tăng tốc độ ăn hay gia tốc đồng bộ., 11 chiều dài cắt quá ngắn: bàn cưa sẽ đâm vào mắt đo. Tăng chiều dài hoặc giảm tốc độ tuyến., 12 bàn cưa không kịp chạy về trước nhát cắt kế tiếp. Tăng chiều dài, tốc độ về, hoặc giảm tốc độ tuyến., 13 bàn lăn ra quá chậm so với nhịp cắt, 20 bàn cưa không đạt tốc độ của ống, 21 sắp hết hành trình mà chưa cắt xong, 22 quá thời gian khi bàn cưa chuẩn bị hoặc chạy về, 23 tới lúc cắt mà lưỡi cưa chưa vào vị trí, 24 kẹp không giữ được ống, 25 kẹp không mở, 30 mắt đo chiều dài không thấy đầu ống, 31 mắt đo chiều dài báo khi ống chưa tới. Lau bụi trên mắt đo., 32 tốc độ tuyến lệch quá 15% so với cài đặt, 33 không có xung từ bánh đo, 34 hết ống trong tuyến, 35 ống thò ra quá dài. Hãy dọn máy., 40 lưỡi cưa bị gãy, cần thay lưỡi, 41 lưỡi cưa không đạt tốc độ quay, 42 lưỡi cưa bị ghì khi cắt. Giảm tốc độ ăn hoặc thay lưỡi mòn., 43 motor lưỡi cưa nhảy bảo vệ, 50 đoạn ống không tới cuối bàn ra, 51 không lật được đoạn ống, 52 bàn ra còn nhiều ống, không cắt tiếp được, 53 ba ống liền nhau sai chiều dài, 60 bó ống không ra khỏi máng *)
    nStepSaw    : UINT;  (* bước: bàn cưa *)
    nStepEye    : UINT;  (* bước: đo chiều dài *)
    nStepOut    : UINT;  (* bước: bàn ra *)
    nStepBundle : UINT;  (* bước: bó ống *)
    nGood       : UINT;  (* ống đạt *)
    nScrap      : UINT;  (* ống loại *)
    nInBundle   : UINT;  (* trong bó *)
    nBundles    : UINT;  (* bó xong *)
    nLastLength : UINT;  (* vừa cắt (0,1 mm) *)
    nDelay      : UINT;  (* trễ lệnh (ms) *)
END_STRUCT
END_TYPE
