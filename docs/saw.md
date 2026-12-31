# Cưa bay cắt ống

![Cưa bay đang cắt ống](saw.png)

Máy cán đẩy ống ra liên tục và không bao giờ dừng, nên cưa phải chạy theo ống. Bàn cưa xuất phát trước nhát cắt, đạt đúng tốc độ của ống, kẹp ống lại, cắt trong khi cả hai cùng chạy, nhả kẹp rồi quay về chờ nhát kế tiếp. Đoạn vừa cắt lăn nhanh ra trước, được đo chiều dài ở cuối bàn rồi lật xuống máng. Ống đạt rơi vào máng bó, ống sai chiều dài rơi vào thùng loại. Đủ số ống thì xích đưa cả bó ra ngoài.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. Với cài đặt mặc định, tuyến chạy 250 mm/s và cắt ống dài 1000 mm, tức 15 ống một phút và mỗi 28 giây một bó 7 ống. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Đồng bộ:** bánh đo cho một thay đổi tín hiệu mỗi 10 mm ống. Chương trình dùng các xung đó để biết tốc độ và vị trí đầu ống. Mắt đo chiều dài đứng trước điểm cắt một chút và sửa lại vị trí đầu ống ngay trước khi bàn cưa xuất phát. Khi bàn cưa đạt tốc độ của ống, lưỡi cưa phải cách đầu ống đúng một chiều dài cắt.
- **Độ trễ:** lệnh từ PLC thật tới trục luôn muộn vài chu kỳ. Lần Chạy đầu tiên, bàn cưa chạy thử 20 mm để đo độ trễ, sau đó chương trình sửa thêm một ít sau mỗi nhát cắt. Ô **Trễ lệnh** cho biết giá trị đang dùng. Khi thử với độ trễ 0, 12 và 24 ms, 114 đoạn ống liên tiếp lệch nhiều nhất 1,5 mm.
- **Thấy rõ ý nghĩa của đồng bộ:** đặt **Tự bù trễ** về 0. Với độ trễ 24 ms, mọi đoạn ống dài thêm từ 4 đến 7 mm và máy dừng sau ba ống loại liền nhau. Khi chạy không có PLC thì độ trễ gần bằng 0 nên hầu như không thấy khác biệt.
- **Dừng:** nếu đang cắt hoặc sắp cắt thì máy cắt xong rồi mới dừng, với cài đặt mặc định mất không quá 4 giây, để không bỏ phí ống. Bấm **Chạy** trong lúc đó thì máy chạy tiếp. Dừng khẩn cấp dừng ngay: tuyến và bàn cưa giảm tốc với cùng một gia tốc nên lưỡi cưa không gãy. Khi chạy lại, máy nhấc lưỡi, mở kẹp và về vị trí chờ trước, đoạn ống bị cắt dở sẽ thành ống loại.
- **Va chạm:** kẹp đóng khi bàn cưa chưa cùng tốc độ với ống, bàn cưa lệch tốc độ hoặc hết hành trình khi còn kẹp, lưỡi chạm ống khi kẹp chưa giữ, lưỡi ăn quá nhanh, chưa quay đủ nhanh hoặc xuống quá sâu, bàn cưa đâm vào mắt đo, ống dồn vào cuối bàn ra, máng lật nâng trúng ống. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.

## Ba trục

| Trục | Hành trình | Vị trí 0 | Tốc độ tối đa | Việc |
|---|---|---|---|---|
| Bàn cưa | 1000 mm | Chỗ chờ, dương là theo chiều ống chạy | 2000 mm/s | Đuổi theo ống rồi quay về |
| Lưỡi cưa | 230 mm | Trên cùng, dương là đi xuống | 800 mm/s | Răng thấp nhất cách đáy ống 175 mm khi ở vị trí 0 |
| Mắt đo | 1000 mm | Cách lưỡi cưa ở chỗ chờ 300 mm | 600 mm/s | Đặt mắt đo theo chiều dài cắt |

Ba trục dùng 10000 xung cho 1 mm, encoder tuyệt đối nên không cần về home.

## Mạng EtherCAT

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Bàn cưa, lưỡi cưa, mắt đo |
| 4 | `AXISSIM-SAW` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_Tuyen`: tuyến ra ống |
| 6 | `AXISSIM-IO16` | `IO_Cua`: kẹp và motor cưa trên bàn cưa |
| 7 | `AXISSIM-IO16` | `IO_Ra`: mắt đo, bàn ra, máng lật, xích đưa bó |

| Module | Kênh | Biến | Ý nghĩa |
|---|---|---|---|
| `IO_Tuyen` | DI 1 | `bPipeLeft` | Còn ống vào tuyến |
| | DI 2 | `bPipeAtSaw` | Ống đã tới bàn cưa |
| | DI 3 | `bWheelPulse` | Xung bánh đo, đổi trạng thái mỗi 10 mm |
| | DO 1 | `bLineRun` | Cho tuyến chạy |
| `IO_Cua` | DI 1, DI 2 | `bClampOpen`, `bClampClosed` | Kẹp đã mở, kẹp đã giữ ống |
| | DI 3 | `bSawAtSpeed` | Lưỡi cưa đủ tốc độ quay |
| | DI 4 | `bSawMotorOk` | Motor cưa không nhảy bảo vệ |
| | DI 5 | `bBladeWhole` | Lưỡi còn nguyên, chỉ kiểm tra được khi lưỡi ở trên cùng |
| | DO 1 | `bClampClose` | Đóng kẹp |
| | DO 2 | `bSawMotor` | Motor lưỡi cưa |
| `IO_Ra` | DI 1 | `bLengthEye` | Mắt đo chiều dài thấy ống |
| | DI 2 | `bTiltEntry` | Ống tới trước bàn lật |
| | DI 3 | `bPieceAtEnd` | Đoạn ống ở cuối bàn |
| | DI 4 | `bLengthOk` | Chiều dài nằm trong dung sai |
| | DI 5, DI 6 | `bTiltHome`, `bTiltDown` | Máng lật nằm ngang, máng lật hết cỡ |
| | DI 7 | `bBinEmpty` | Máng bó trống |
| | DO 1 | `bRollers` | Bàn lăn ra |
| | DO 2, DO 3 | `bTiltGood`, `bTiltScrap` | Lật vào máng bó, lật vào thùng loại |
| | DO 4 | `bBundleOut` | Xích đưa bó ra |

## Công thức

- **Ống:** tốc độ tuyến, chiều dài cắt, đường kính, số ống một bó và dung sai. Đường kính mới có hiệu lực từ lần Chạy kế tiếp. Khi đổi tốc độ lúc đang chạy, tuyến chỉ đổi 4 mm/s mỗi giây để nhát cắt đang làm không bị lệch.
- **Cưa:** tốc độ ăn lưỡi, gia tốc đồng bộ, tốc độ và gia tốc chạy về, bù chiều dài, tự bù trễ. Tuyến và bàn cưa dùng chung gia tốc đồng bộ khi tăng tốc và khi dừng.
- **Bàn ra:** tốc độ bàn lăn.
- **Tuyến thực tế:** dao động tốc độ và sai số bánh đo. PLC không nhận hai số này và cũng không nhận dung sai, nó chỉ thấy tín hiệu `bLengthOk`.

Nếu công thức không thể chạy được, máy báo lỗi 10 đến 13 ngay khi bấm Chạy và không trục nào chuyển động. Ví dụ, với tốc độ 400 mm/s và chiều dài 1000 mm thì bàn cưa sẽ đâm vào mắt đo (lỗi 11).

## Giả lập sự cố

| Sự cố | Máy phản ứng |
|---|---|
| Tuyến chạy nhanh | Ống ra nhanh hơn 6% và không đều. Máy vẫn cắt được nhờ bánh đo, nhưng sai số tăng lên khoảng 2,5 mm nên có thể có ống loại. |
| Lưỡi cưa mòn | Lưỡi bị ghì, lỗi 42. Giảm tốc độ ăn xuống dưới 80 mm/s thì chạy tiếp được, thường phải giảm cả tốc độ tuyến. |
| Gãy lưỡi cưa | Lỗi 40 khi lưỡi lên tới trên cùng. Nhát cắt đó không được tính. |
| Kẹp không đóng | Lỗi 24 trước khi lưỡi chạm ống. Nếu kẹp nhả giữa nhát cắt thì lưỡi cưa gãy. |
| Hỏng mắt đo | Lỗi 30 khi bánh đo cho biết ống phải tới rồi. |
| Bụi che mắt đo | Lỗi 31. Nếu bụi che đúng ngay trước khi ống tới thì máy không phân biệt được, và đoạn đó bị loại khi đo lại. |
| Hết ống | Cắt xong nhát đang làm, rồi báo lỗi 34. |
| Nhảy motor cưa | Lỗi 43, tuyến và bàn cưa cùng dừng. |
| Kẹt bánh đo | Lỗi 33 sau khoảng 0,4 giây. |
| Hỏng mắt cuối bàn | Lỗi 50, đoạn sau được giữ lại trước bàn lật. |

Ngoài ra có thể giả lập lỗi drive và đứt cáp trước từng trục hoặc từng module I/O. Drive bàn cưa lỗi đúng lúc đang cắt thì ống vẫn trôi và lưỡi cưa gãy, giống như trên máy thật.

## Chương trình CODESYS

- `ST_VaoSaw`, `ST_RaSaw`, `ST_CongThucSaw`, `ST_TrangThaiSaw`, `GVL_Saw`, `FB_Saw` (chu trình), `PLC_SAW` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_SAW` trong EtherCAT_Task. Tên ba trục SoftMotion: `Truc_BanCua`, `Truc_LuoiCua`, `Truc_MatDo`.
- Script tạo sẵn project: chạy `01_cai_esi.py` rồi `07_tao_saw.py` trong `codesys/tao-project/`. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-SAW`.
- Mã lỗi chung: 1 dừng khẩn cấp, 2 va chạm, 3 trục servo chưa sẵn sàng, 4 mất kết nối với một module I/O.
- Mã lỗi công thức: 10 hành trình bàn cưa không đủ, 11 chiều dài cắt quá ngắn, 12 bàn cưa không kịp chạy về, 13 bàn lăn quá chậm.
- Mã lỗi bàn cưa: 20 không đạt tốc độ của ống, 21 sắp hết hành trình mà chưa cắt xong, 22 quá thời gian, 23 lưỡi cưa chưa vào vị trí khi tới lúc cắt, 24 kẹp không giữ được ống, 25 kẹp không mở.
- Mã lỗi đo ống: 30 mắt đo không thấy ống, 31 mắt đo báo khi ống chưa tới, 32 tốc độ tuyến lệch quá 15%, 33 không có xung bánh đo, 34 hết ống, 35 ống thò ra quá dài.
- Mã lỗi lưỡi cưa: 40 gãy, 41 không đạt tốc độ quay, 42 bị ghì khi cắt, 43 motor nhảy bảo vệ.
- Mã lỗi bàn ra: 50 đoạn ống không tới cuối bàn, 51 không lật được, 52 còn nhiều ống trên bàn, 53 ba ống liền nhau sai chiều dài, 60 bó ống không ra khỏi máng.

`FB_Saw` được so từng chu kỳ với chu trình trong AxisSim trong mọi bài thử, có dừng giữa chừng, sự cố và lệnh tới muộn 24 ms. Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.
