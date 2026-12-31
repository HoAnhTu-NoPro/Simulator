# Quấn màng pallet

![Máy quấn màng đang quấn pallet](wrapper.png)

Máy quấn màng co kiểu bàn xoay. Băng con lăn đưa pallet vào bàn xoay, tấm ép hạ xuống giữ tải, bàn xoay quay và kéo màng từ cụm màng chạy lên xuống trên cột. Pallet mặc định cao từ 1100 đến 1700 mm, mỗi pallet một chiều cao khác nhau, nên máy phải tự tìm đỉnh tải.

Một chu trình gồm các bước sau:

1. Băng vào đưa pallet tới cuối băng. Mắt thần kiểm tra chiều cao và độ lệch của tải trước khi cho vào máy.
2. Bàn xoay đứng ở góc nhận, con lăn của băng vào và của bàn xoay cùng chạy để kéo pallet vào giữa bàn.
3. Tấm ép hạ nhanh tới khi mắt thần của nó thấy tải, rồi hạ chậm tới khi chạm. Vị trí lúc chạm cho biết chiều cao tải.
4. Chương trình tính số vòng cần quấn và chọn chiều quay còn nhiều hành trình hơn. Vì vậy bàn xoay có hành trình hữu hạn mà không bao giờ hết giữa chừng khi chạy bình thường.
5. Kẹp giữ đầu màng trong 1,25 vòng đầu, sau đó mở ra vì màng đã tự bám.
6. Máy quấn chân, quấn xoắn đi lên theo độ chồng mép, quấn đỉnh khi mắt thần trên cụm màng qua khỏi đỉnh tải, rồi quấn xoắn đi xuống.
7. Bàn xoay quấn thêm một vòng ở chân và dừng đúng góc nhận. Kẹp giữ màng, dây nóng cắt màng, chổi gạt đuôi màng dính vào tải.
8. Tấm ép lên, pallet ra băng ra. Camera kiểm tra lớp màng, sau đó xe nâng lấy pallet đi.

Với cài đặt mặc định, mỗi pallet mất khoảng 92 giây, tức khoảng 39 pallet mỗi giờ.

Màng được mô phỏng đúng theo chỗ nó dính. Mặt tải được chia thành dải cao 25 mm và 24 góc, mỗi ô đếm số lớp màng mà cụm màng thật sự đã phủ lên. Camera chỉ báo đạt khi mọi dải từ chân tới đỉnh có đủ số lớp ở góc mỏng nhất, chân tải có đủ số lớp chân, và đuôi màng không bị bung. Màng quá chùng thì không được tính là một lớp.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Thay cuộn màng:** lắp cuộn mới. **Xâu lại màng:** dùng sau khi màng đứt hoặc tuột. Đầu màng được đưa vào kẹp, hoặc dán lên tải nếu tải đã có màng. Hai nút này chỉ có tác dụng khi bàn xoay đứng yên.
- **Sửa tải ở băng vào:** bỏ bớt phần tải quá cao và xếp tải ngay ngắn.
- **Dọn máy:** lấy hết pallet ra, xâu lại màng và thay cuộn nếu cuộn sắp hết.

Sau khi đứt màng, máy dừng với lỗi 40. Bấm **Xâu lại màng**, **Xóa lỗi** rồi **Chạy**. Cụm màng về lại trước chỗ đứt một bước màng, quấn một vòng ở đó rồi đi tiếp bước đang dở, nên pallet vẫn đủ lớp.

## Ba trục servo

| Trục | Hành trình | Điểm 0 | Tốc độ tối đa | Ghi chú |
|---|---|---|---|---|
| `Truc_Ban`, bàn xoay | Từ -100 đến 19900 độ | Góc nhận pallet | 130 độ/s | Mỗi bội số của 360 độ là một góc nhận, có 55 vòng |
| `Truc_Mang`, nâng màng | 1800 mm | Mép dưới của màng ngang mặt con lăn | 800 mm/s | Dương là đi lên, màng rộng 500 mm |
| `Truc_Ep`, tấm ép | 1900 mm | Tấm ép cao 2250 mm trên mặt con lăn | 800 mm/s | Dương là đi xuống |

Cả ba trục dùng 10000 xung cho 1 mm hoặc 1 độ, encoder tuyệt đối nên không cần về home.

## Mạng EtherCAT của máy quấn màng

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Bàn xoay, nâng màng, tấm ép |
| 4 | `AXISSIM-WRP` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_BangTai`: băng vào và băng ra |
| 6 | `AXISSIM-IO16` | `IO_BanXoay`: bàn xoay, kẹp và cắt màng |
| 7 | `AXISSIM-IO16` | `IO_CotMang`: cụm màng và tấm ép |

Tín hiệu vào:

| Kênh | Biến | Ý nghĩa khi TRUE |
|---|---|---|
| `IO_BangTai` DI 1 | `bPalletWait` | Có pallet ở cuối băng vào |
| `IO_BangTai` DI 2 | `bTooHigh` | Tải cao hơn 2030 mm |
| `IO_BangTai` DI 3 | `bShifted` | Tải xếp lệch, nhô ra khỏi pallet |
| `IO_BangTai` DI 4 | `bGapInFree` | Khe giữa băng vào và bàn xoay thông |
| `IO_BangTai` DI 5 | `bGapOutFree` | Khe giữa bàn xoay và băng ra thông |
| `IO_BangTai` DI 6 | `bOutFree` | Cuối băng ra trống |
| `IO_BangTai` DI 7 | `bWrapOk` | Camera báo màng của pallet trên băng ra đạt |
| `IO_BanXoay` DI 1 | `bPalletOn` | Pallet đã vào hết bàn xoay |
| `IO_BanXoay` DI 2 | `bTableHome` | Bàn xoay ở góc nhận, sai không quá 1,5 độ |
| `IO_BanXoay` DI 3, 4 | `bClampOpened`, `bClampShut` | Kẹp màng đã mở, đã đóng |
| `IO_BanXoay` DI 5, 6 | `bCutOut`, `bCutHome` | Tay cắt đã vươn, đã thu |
| `IO_BanXoay` DI 7 | `bWireHot` | Dây cắt đủ nóng |
| `IO_BanXoay` DI 8, 9 | `bWipeOut`, `bWipeHome` | Tay gạt đã vươn, đã thu |
| `IO_CotMang` DI 1 | `bLoadTop` | Mắt thần cao hơn mép dưới của màng 550 mm còn thấy tải |
| `IO_CotMang` DI 2 | `bPressNear` | Tải cách tấm ép dưới 250 mm |
| `IO_CotMang` DI 3 | `bPressOn` | Tấm ép đã chạm tải |
| `IO_CotMang` DI 4 | `bFilmOk` | Màng còn căng, không đứt và không tuột |
| `IO_CotMang` DI 5 | `bFilmLow` | Cuộn màng còn dưới 60 m |

Các mắt thần ở hai khe và ở cuối băng ra báo TRUE khi đường trống. Khi chúng hỏng, chương trình coi như bị che và không cho bàn xoay quay.

Tín hiệu ra:

| Kênh | Biến | Việc |
|---|---|---|
| `IO_BangTai` DO 1, 2 | `bInfeedRun`, `bOutfeedRun` | Chạy băng vào, băng ra |
| `IO_BanXoay` DO 1 | `bTableRun` | Chạy con lăn của bàn xoay |
| `IO_BanXoay` DO 2 | `bClampOpen` | Mở kẹp màng. Khi FALSE, lò xo đóng kẹp lại |
| `IO_BanXoay` DO 3 | `bWireHeat` | Đốt nóng dây cắt |
| `IO_BanXoay` DO 4 | `bCutter` | Vươn tay cắt |
| `IO_BanXoay` DO 5 | `bWiper` | Vươn tay gạt |
| `IO_CotMang` DO 1 | `bFilmFeed` | Chạy bộ kéo giãn màng. Phải bật trong suốt thời gian bàn xoay quay, kể cả lúc đang hãm |

## Công thức

- **Quấn màng:** số vòng chân (3), số vòng đỉnh (2), chồng mép (50 %), phủ qua đỉnh (50 mm), cao độ chân (0 mm). Cao độ chân có thể dạy bằng nút **Lấy Cao độ chân** khi chạy tay.
- **Tốc độ:** tốc độ quấn (12 vòng/phút), gia tốc bàn xoay (60 độ/s²), tốc độ cụm màng, tốc độ nhanh, tốc độ chạm và gia tốc của tấm ép.
- **Cụm màng:** lực căng (120 N), kéo giãn trước (200 %), chiều dài cuộn mới (1500 m). Đây là các núm chỉnh trên cụm màng, không gửi xuống PLC. Màng chịu được 300 N khi kéo giãn tới 200 % và yếu dần khi kéo giãn nhiều hơn. Lực căng tăng thêm khi bàn xoay tăng tốc, nên lực căng quá lớn hoặc gia tốc quá cao đều làm đứt màng.
- **Pallet:** nhịp cấp, chiều cao tải thấp nhất và cao nhất, thời gian chờ xe nâng.
- **Kiểm tra màng:** số lớp tối thiểu (2) và số lớp chân tối thiểu (3) mà camera đòi hỏi.

## Sự cố nên thử

- **Màng rách giữa chừng**, **Cuộn màng cạn**, **Hỏng báo sắp hết màng**, **Kẹp không giữ màng**. Khi cảm biến còn tốt, máy báo thay cuộn trước khi nhận pallet mới. Khi cảm biến hỏng, màng hết ngay trên pallet.
- **Tải quá cao**, **Tải xếp lệch**: máy dừng khi pallet còn ở băng vào.
- **Hỏng mắt thần đỉnh tải**, **Kẹt mắt thần đỉnh tải**: chương trình so mắt thần với chiều cao mà tấm ép đo được, nên cả hai trường hợp đều bị phát hiện.
- **Hỏng mắt thần bàn xoay**, **Hỏng mắt thần khe**, **Hỏng mắt thần băng vào**, **Hỏng mắt thần tấm ép**, **Hỏng công tắc tấm ép**.
- **Mất khí nén**, **Dây cắt không nóng**, **Hết pallet**, lỗi drive, đứt cáp trước từng trục hoặc từng module I/O.

**Va chạm:** nếu chương trình ra lệnh sai, máy dừng và báo lý do. Các trường hợp là con lăn chạy khi bàn xoay lệch góc nhận hoặc khi tấm ép còn ép trên tải, bàn xoay quay khi pallet còn vắt ngang khe hoặc khi tay cắt, tay gạt còn vươn ra, tấm ép xuống quá sâu, bàn xoay quay nhanh khi chưa ép tải, tải quá cao đâm vào tấm ép, tải lệch quệt vào kẹp màng, hai pallet đâm vào nhau, pallet đi ra khi màng chưa cắt. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.

## Mã lỗi

| Mã | Ý nghĩa |
|---|---|
| 1, 2, 3, 4 | Dừng khẩn cấp, va chạm, trục servo chưa sẵn sàng, mất kết nối với một module I/O |
| 11, 12 | Tải quá cao, tải xếp lệch. Sửa tải ở băng vào |
| 13 | Khe vào bị che khi không nạp pallet, thường do mắt thần cuối băng vào hỏng |
| 20, 21 | Pallet không vào kịp bàn xoay, pallet không nằm gọn trên bàn xoay |
| 22, 23 | Bàn xoay không ở góc nhận, các trục không về được vị trí chờ |
| 30, 31 | Tấm ép không chạm tải, mắt thần của tấm ép không thấy tải |
| 40, 41, 42 | Màng đứt, kẹp không giữ được màng, cuộn màng sắp hết hoặc đã hết |
| 43 | Công thức cần nhiều vòng hơn hành trình của bàn xoay |
| 44 | Mắt thần đỉnh tải báo sai so với tấm ép |
| 45 | Trục đứng yên quá lâu khi đang quấn |
| 50, 51, 52 | Kẹp màng không đóng hoặc không mở, dây cắt không nóng, tay cắt hoặc tay gạt không tới vị trí |
| 60 | Quá thời gian khi đưa pallet ra |
| 61 | Ba pallet liên tiếp quấn không đạt |

## Chương trình CODESYS của máy quấn màng

- `ST_VaoWrapper`, `ST_RaWrapper`, `ST_CongThucWrapper`, `ST_TrangThaiWrapper`, `GVL_Wrapper`, `FB_Wrapper` (chu trình), `PLC_WRAPPER` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_WRAPPER` trong EtherCAT_Task.
- Script tạo sẵn project: chạy `01_cai_esi.py` rồi `08_tao_wrapper.py` trong `codesys/tao-project/`. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-WRP`.
- Khi mất module I/O, máy dừng và chạy lại theo cùng cách với palletizer.

`FB_Wrapper` được so từng chu kỳ với chu trình trong AxisSim bằng một bộ dịch ST riêng, trong mọi bài kiểm tra có chạy chương trình, kể cả khi lệnh tới máy trễ 6 chu kỳ 4 ms. Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.
