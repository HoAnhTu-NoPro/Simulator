# Wheel sorter phân loại kiện

![Wheel sorter đang phân loại kiện](sorter.png)

Dây chuyền phân loại kiện hàng bằng ba bàn bánh xe xoay. Kiện dài ngắn khác nhau đi từ băng cấp sang băng tách, được thả từng kiện một vào băng chính với khoảng cách đều, rồi chui qua cổng máy quét mã vạch. Máy quét báo số máng của từng kiện. Chương trình nhớ kiện nào đang ở đâu trên băng, và mỗi bàn bánh xe xoay sang trái hoặc sang phải đúng lúc để đưa kiện vào một trong sáu máng. Kiện không đọc được mã, kiện có máng đang đầy và kiện lạ đi thẳng tới cuối băng.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. Với cài đặt mặc định, máy phân loại khoảng 3000 kiện mỗi giờ (50 kiện mỗi phút). **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Cách kiện chuyển động:** kiện chỉ đi khi có băng hoặc bánh xe kéo ở bên dưới, và đi theo hướng của bánh. Bánh xoay sai góc hoặc xoay khi kiện còn ở trên bàn thì kiện bị lệch, vào sai máng hoặc đâm vào mép máng.
- **Xoay bánh:** bánh chỉ xoay khi kiện trước đã rời bàn và phải xong trước khi kiện sau tới. Nếu không kịp, chương trình cho băng chính dừng chờ. Bàn bánh xe có thể quay một mình để đẩy nốt kiện đang rẽ vào máng.
- **Theo dõi kiện:** chương trình đếm xung đo băng để biết vị trí từng kiện, rồi so lại ở mắt thần trước mỗi trạm và ở cuối băng. Kiện bị lấy đi được tính là mất dấu. Kiện không có trong danh sách, hoặc có chiều dài khác hẳn lúc quét, không được cho rẽ.
- **Máng đầy:** đèn của máng sáng và kiện của máng đó đi tới cuối băng, được đếm ở **Không rẽ được**. Khi máng được lấy bớt hàng, kiện lại rẽ vào như thường. Khi cuối băng đầy, cả dây chuyền chờ có người lấy.
- **Màu của kiện** cho biết máng mà nó phải vào. Ở cuối mỗi máng, kiện được lấy ra và xếp vào xe lồng.
- **Va chạm:** kiện đâm vào mép máng, đâm vào kiện đang kẹt, hoặc rơi khỏi băng thì máy dừng và báo lý do. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.
- **Dọn máy:** nút này lấy hết kiện ra khỏi băng và máng. Dùng khi đã xóa lỗi mà máy vẫn báo lỗi lại, ví dụ một kiện kẹt dưới mắt thần.

## Ba trục servo

| Trục | Việc | Hành trình | Gốc | Tốc độ tối đa | Gia tốc tối đa |
|---|---|---|---|---|---|
| Xoay 1 | Góc bánh xe trạm 1 | 100 độ, từ -50 tới +50 | Giữa hành trình, bánh thẳng | 1200 độ/s | 30000 độ/s² |
| Xoay 2 | Góc bánh xe trạm 2 | 100 độ, từ -50 tới +50 | Giữa hành trình, bánh thẳng | 1200 độ/s | 30000 độ/s² |
| Xoay 3 | Góc bánh xe trạm 3 | 100 độ, từ -50 tới +50 | Giữa hành trình, bánh thẳng | 1200 độ/s | 30000 độ/s² |

Góc dương đưa kiện sang trái, góc âm đưa kiện sang phải, nhìn theo chiều băng chạy. Các bánh quay để đẩy kiện nhờ động cơ riêng, bật bằng tín hiệu ra **Bánh xe trạm quay**.

## Công thức

| Thông số | Mặc định | Khoảng cho phép | Ý nghĩa |
|---|---|---|---|
| Tốc độ băng | 1400 mm/s | 300 đến 1800 | Tốc độ băng chính và ba bàn bánh xe |
| Khoảng cách kiện | 1250 mm | 800 đến 4000 | Từ đuôi kiện trước tới đầu kiện sau |
| Tốc độ xoay | 900 độ/s | 100 đến 1200 | Tốc độ xoay bánh |
| Gia tốc xoay | 20000 độ/s² | 500 đến 30000 | Gia tốc xoay bánh |
| Góc rẽ | 45 độ | 40 đến 48 | Góc của bánh khi rẽ |
| Nhịp kiện tới | 1,0 s | 0,3 đến 60 | Thời gian giữa hai kiện tới băng cấp |
| Kiện dài nhất | 500 mm | 200 đến 600 | Kiện dài từ 200 mm tới số này |
| Mã không đọc được | 4 % | 0 đến 100 | Tỉ lệ kiện có mã hỏng |
| Nhịp lấy hàng ở máng | 1,2 s | 0,5 đến 60 | Thời gian lấy một kiện ở cuối máng |

Khoảng cách kiện phải đủ để kiện trước rời bàn và bánh xoay từ bên này sang bên kia. Nếu quá ngắn, máy không chạy và báo lỗi 10. Với tốc độ băng v, góc rẽ A, tốc độ xoay S và gia tốc xoay G, khoảng cách ít nhất là:

```
500 + 0,26 v + v (2 A / S + S / G + 0,1)
```

Số hạng `500 + 0,26 v` không bao giờ nhỏ hơn 690. Với cài đặt mặc định, khoảng cách ít nhất là 1207 mm. Muốn chạy nhanh hơn, hãy tăng tốc độ xoay và giảm khoảng cách kiện.

## Thử sự cố

| Sự cố | Điều xảy ra |
|---|---|
| Mã vạch mờ | Mọi kiện đi tới cuối băng và được đếm ở **Không đọc được** |
| Hỏng máy quét | Ba kiện liên tiếp không có trả lời thì máy dừng với lỗi 24 |
| Không lấy hàng máng trái 1 | Máng đầy dần, đèn sáng, kiện của nó đi tới cuối băng |
| Hỏng mắt thần trạm 2 | Trạm 3 hoặc cuối băng thấy kiện mà trạm 2 không thấy, máy dừng với lỗi 32 |
| Hỏng mắt thần máng trái 1 | Kiện đã rẽ mà không thấy vào máng, máy dừng với lỗi 61 |
| Hỏng mắt thần băng tách | Kiện tới máy quét mà không được thả, máy dừng với lỗi 21 |
| Mất xung đo băng | Máy dừng với lỗi 11. Khi chạy lại, kiện còn trên băng không được cho rẽ nữa |
| Kẹt kiện trước trạm 2 | Mắt thần bị che quá lâu, máy dừng với lỗi 42 |
| Hết kiện | Máy chạy không và chờ, không báo lỗi |

Nút **Lấy bớt một kiện** nhấc một kiện ra khỏi băng chính. Nút **Đặt thêm một kiện** đặt một kiện chưa quét vào sau máy quét. Cả hai không làm kiện khác vào sai máng: kiện bị lấy được đếm ở **Mất dấu**, kiện đặt thêm được đếm ở **Kiện lạ** và đi tới cuối băng. Ngoài ra còn có lỗi drive và đứt cáp trước từng trục hoặc từng module I/O.

## Mạng EtherCAT của máy phân loại

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Trục xoay bánh của trạm 1, 2 và 3 (độ) |
| 4 | `AXISSIM-WSR` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_Nap`: băng cấp, băng tách, băng chính, máy quét |
| 6 | `AXISSIM-IO16` | `IO_Tram1`: trạm rẽ 1 và hai máng của nó |
| 7 | `AXISSIM-IO16` | `IO_Tram2`: trạm rẽ 2 và hai máng của nó |
| 8 | `AXISSIM-IO16` | `IO_Tram3`: trạm rẽ 3, hai máng của nó và cuối băng |

Cả ba trục dùng 10000 xung cho 1 độ, encoder tuyệt đối nên không cần về home. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-WSR`.

Tín hiệu vào, theo thứ tự kênh trên từng module:

| Module | Kênh | Biến | Ý nghĩa |
|---|---|---|---|
| `IO_Nap` | DI 1 | `stVao.bEyeMeter` | Kiện ở cuối băng tách |
| `IO_Nap` | DI 2 | `stVao.bEyeScan` | Kiện vào máy quét |
| `IO_Nap` | DI 3 | `stVao.bPulse` | Xung đo băng, 50 mm mỗi cạnh |
| `IO_Nap` | DI 4 | `stVao.bReadDone` | Đã đọc mã |
| `IO_Nap` | DI 5 | `stVao.bNoRead` | Không đọc được mã |
| `IO_Nap` | DI 6 | `stVao.bAddress1` | Địa chỉ, bit 1 |
| `IO_Nap` | DI 7 | `stVao.bAddress2` | Địa chỉ, bit 2 |
| `IO_Nap` | DI 8 | `stVao.bAddress4` | Địa chỉ, bit 4 |
| `IO_Tram1` | DI 1 | `stVao.bEyeBed1` | Kiện trước trạm 1 |
| `IO_Tram1` | DI 2 | `stVao.bInLeft1` | Kiện vào máng trái 1 |
| `IO_Tram1` | DI 3 | `stVao.bInRight1` | Kiện vào máng phải 1 |
| `IO_Tram1` | DI 4 | `stVao.bFullLeft1` | Máng trái 1 đầy |
| `IO_Tram1` | DI 5 | `stVao.bFullRight1` | Máng phải 1 đầy |
| `IO_Tram2` | DI 1 | `stVao.bEyeBed2` | Kiện trước trạm 2 |
| `IO_Tram2` | DI 2 | `stVao.bInLeft2` | Kiện vào máng trái 2 |
| `IO_Tram2` | DI 3 | `stVao.bInRight2` | Kiện vào máng phải 2 |
| `IO_Tram2` | DI 4 | `stVao.bFullLeft2` | Máng trái 2 đầy |
| `IO_Tram2` | DI 5 | `stVao.bFullRight2` | Máng phải 2 đầy |
| `IO_Tram3` | DI 1 | `stVao.bEyeBed3` | Kiện trước trạm 3 |
| `IO_Tram3` | DI 2 | `stVao.bInLeft3` | Kiện vào máng trái 3 |
| `IO_Tram3` | DI 3 | `stVao.bInRight3` | Kiện vào máng phải 3 |
| `IO_Tram3` | DI 4 | `stVao.bFullLeft3` | Máng trái 3 đầy |
| `IO_Tram3` | DI 5 | `stVao.bFullRight3` | Máng phải 3 đầy |
| `IO_Tram3` | DI 6 | `stVao.bEyeEnd` | Kiện tới cuối băng |
| `IO_Tram3` | DI 7 | `stVao.bFullEnd` | Máng cuối băng đầy |

Tín hiệu ra:

| Module | Kênh | Biến | Ý nghĩa |
|---|---|---|---|
| `IO_Nap` | DO 1 | `stRa.bFeedBelt` | Băng cấp |
| `IO_Nap` | DO 2 | `stRa.bMeterBelt` | Băng tách |
| `IO_Nap` | DO 3 | `stRa.bMainBelt` | Băng chính |
| `IO_Nap` | DO 4 | `stRa.bScan` | Cho phép quét |
| `IO_Tram1` | DO 1 | `stRa.bWheels1` | Bánh xe trạm 1 quay |
| `IO_Tram1` | DO 2 | `stRa.bLampLeft1` | Đèn máng trái 1 đầy |
| `IO_Tram1` | DO 3 | `stRa.bLampRight1` | Đèn máng phải 1 đầy |
| `IO_Tram2` | DO 1 | `stRa.bWheels2` | Bánh xe trạm 2 quay |
| `IO_Tram2` | DO 2 | `stRa.bLampLeft2` | Đèn máng trái 2 đầy |
| `IO_Tram2` | DO 3 | `stRa.bLampRight2` | Đèn máng phải 2 đầy |
| `IO_Tram3` | DO 1 | `stRa.bWheels3` | Bánh xe trạm 3 quay |
| `IO_Tram3` | DO 2 | `stRa.bLampLeft3` | Đèn máng trái 3 đầy |
| `IO_Tram3` | DO 3 | `stRa.bLampRight3` | Đèn máng phải 3 đầy |
| `IO_Tram3` | DO 4 | `stRa.bLampEnd` | Đèn cuối băng đầy |

Xung đo băng đổi trạng thái sau mỗi 50 mm băng chạy. Địa chỉ là số máng dạng nhị phân, đọc cùng lúc với **Đã đọc mã**: 1 là trái 1, 2 là phải 1, 3 là trái 2, 4 là phải 2, 5 là trái 3, 6 là phải 3.

## Chương trình CODESYS của máy phân loại

- `ST_VaoSorter`, `ST_RaSorter`, `ST_CongThucSorter`, `ST_TrangThaiSorter`, `GVL_Sorter`, `FB_Sorter` (chu trình), `PLC_SORTER` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_SORTER` trong EtherCAT_Task. Tên ba trục SoftMotion: `Truc_Xoay1`, `Truc_Xoay2`, `Truc_Xoay3`.
- Script tạo sẵn project: chạy trong CODESYS bằng **Tools > Scripting > Execute Script File**, `01_cai_esi.py` trước rồi `04_tao_sorter.py` trong `codesys/tao-project/`.
- Khi mất module I/O, máy dừng và chạy lại theo cùng cách với palletizer.
- Lệnh từ PLC thật tới máy trễ vài chu kỳ. Chương trình đã tính sẵn phần trễ này: các bài thử chạy đúng khi mọi lệnh trễ 6 chu kỳ 4 ms.

Mã lỗi:

| Mã | Ý nghĩa |
|---|---|
| 1 | Dừng khẩn cấp |
| 2 | Va chạm |
| 3 | Trục servo chưa sẵn sàng |
| 4 | Mất kết nối với một module I/O |
| 10 | Khoảng cách kiện quá ngắn: bánh xe không kịp xoay giữa hai kiện. Tăng khoảng cách hoặc giảm tốc độ băng |
| 11 | Mất xung đo băng, không theo dõi được kiện |
| 12 | Quá nhiều kiện trên băng |
| 20 | Kiện không rời băng tách |
| 21 | Mắt thần băng tách báo sai: kiện đi qua mà không được thả |
| 22 | Kiện không tới mắt thần máy quét |
| 23 | Kẹt kiện ở mắt thần máy quét |
| 24 | Máy quét không trả lời ba kiện liên tiếp |
| 31 | Mắt thần trước trạm 1 hỏng: trạm sau thấy kiện mà nó không thấy |
| 32 | Mắt thần trước trạm 2 hỏng: trạm sau thấy kiện mà nó không thấy |
| 33 | Mắt thần trước trạm 3 hỏng: cuối băng thấy kiện mà nó không thấy |
| 34 | Mắt thần cuối băng không thấy ba kiện liên tiếp |
| 41 | Kẹt kiện ở mắt thần trước trạm 1 |
| 42 | Kẹt kiện ở mắt thần trước trạm 2 |
| 43 | Kẹt kiện ở mắt thần trước trạm 3 |
| 44 | Kẹt kiện ở mắt thần cuối băng |
| 51 | Bánh xe trạm 1 không tới góc đặt |
| 52 | Bánh xe trạm 2 không tới góc đặt |
| 53 | Bánh xe trạm 3 không tới góc đặt |
| 61 | Kiện rẽ ở trạm 1 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng |
| 62 | Kiện rẽ ở trạm 2 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng |
| 63 | Kiện rẽ ở trạm 3 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng |
| 64 | Cuối băng đầy, không ai lấy kiện |
| 71 | Mắt thần báo đầy của trạm 1 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che |
| 72 | Mắt thần báo đầy của trạm 2 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che |
| 73 | Mắt thần báo đầy của trạm 3 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che |
| 74 | Mắt thần báo đầy ở cuối băng không thấy kiện đã đi qua |

`FB_Sorter` đã được so từng chu kỳ với chu trình trong AxisSim bằng một bộ dịch ST riêng, có dừng giữa chừng, sự cố và lệnh trễ. Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.

## Giới hạn của máy phân loại

- Mắt thần hỏng hoặc bị che mãi làm máy dừng với mã lỗi. Riêng mắt thần báo đầy của máng bị che mãi thì đèn của máng sáng, và kiện của máng đó đi tới cuối băng. Bit địa chỉ của máy quét bị đứt dây thì chương trình không thể biết, và kiện vào sai máng hoặc bị coi là không đọc được.
- Kiện bị lấy đi ở giữa mắt thần và bàn bánh xe đang rẽ làm máy dừng với lỗi 61, 62 hoặc 63, vì chương trình không phân biệt được với kiện kẹt ở cửa máng.
