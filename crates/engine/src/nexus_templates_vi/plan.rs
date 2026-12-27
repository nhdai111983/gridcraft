//! Templates for planning and keeping track: tasks, stock, a budget, household spending, a week's
//! schedule and a class's marks. Lists to choose from, warnings in colour and charts work as
//! soon as the sample lines are typed over.

use serde_json::json;

use super::Build;

const RED: &str = "lightRedFillDarkRedText";
const GREEN: &str = "greenFill";
const YELLOW: &str = "yellowFill";

impl Build<'_> {
    /// Colour the cells of `range` where `formula` (written for its first cell) holds.
    fn colour_when(&mut self, range: &str, formula: &str, preset: &str) {
        self.run("home.conditionalFormat", json!({"range": range, "rule": {"type": "expression", "formula": formula, "preset": preset}}));
    }
    /// A list to choose from in `range`.
    fn choices(&mut self, range: &str, list: &str) {
        self.run("data.validation", json!({"range": range, "type": "list", "formula1": list, "dropdown": true}));
    }
    fn dates(&mut self, range: &str) {
        self.run("home.numberFormat", json!({"range": range, "code": "dd/mm/yyyy"}));
        self.center(range);
    }
    fn percent(&mut self, range: &str) {
        self.run("home.numberFormat", json!({"range": range, "code": "0%"}));
    }
    /// Printed on A4 across, one page wide.
    fn landscape(&mut self) {
        self.run("pageLayout.pageSetup", json!({"orientation": "landscape", "paper": "A4", "fitWidth": 1, "fitHeight": 0}));
    }
    fn note(&mut self, cell: &str, text: &str) {
        self.values(cell, json!([[text]]));
        self.italic(cell);
    }
    fn chart(&mut self, kind: &str, range: &str, title: &str, at: &str) {
        self.run("insert.chart", json!({"range": range, "type": kind, "title": title, "at": at, "width": 460, "height": 280}));
    }
}

pub(super) fn tasks(b: &mut Build) {
    b.title("A1:I1", "BẢNG THEO DÕI CÔNG VIỆC");
    b.values("A3", json!([["Dự án, bộ phận:", null, "[Tên dự án]"]]));
    b.values("E3", json!([["Tổng số việc", null, "Đã xong", "Quá hạn"]]));
    b.formula("E4", "=COUNTA(B7:B16)");
    b.formula("G4", "=COUNTIF(F7:F16,\"Xong\")");
    b.formula("H4", "=COUNTIF(H7:H16,\"<0\")");
    b.bold("E3:H4");
    b.center("E3:H4");
    b.header("A6", "A6:I6", &["STT", "Công việc", "Người phụ trách", "Bắt đầu", "Hạn xong", "Trạng thái", "Tiến độ", "Còn lại (ngày)", "Ghi chú"]);
    let rows = [
        ("Khảo sát yêu cầu khách hàng", "Nguyễn Văn A", (1, 4), (1, 8), "Xong", 1.0),
        ("Lập báo giá", "Trần Thị B", (1, 8), (1, 12), "Đang làm", 0.6),
        ("Ký duyệt kế hoạch", "[Người phụ trách]", (1, 12), (1, 15), "Chưa làm", 0.0),
        ("Triển khai", "Lê Văn C", (1, 18), (1, 29), "Chưa làm", 0.0),
    ];
    for r in 7..=16usize {
        if let Some((what, who, from, to, state, done)) = rows.get(r - 7) {
            b.values(&format!("A{r}"), json!([[r - 6, what, who]]));
            b.formula(&format!("D{r}"), &format!("=DATE(2027,{},{})", from.0, from.1));
            b.formula(&format!("E{r}"), &format!("=DATE(2027,{},{})", to.0, to.1));
            b.values(&format!("F{r}"), json!([[state, done]]));
        } else {
            b.values(&format!("A{r}"), json!([[r - 6]]));
        }
        b.formula(&format!("H{r}"), &format!("=IF(OR(E{r}=\"\",F{r}=\"Xong\"),\"\",E{r}-TODAY())"));
    }
    b.choices("F7:F16", "Chưa làm,Đang làm,Chờ duyệt,Xong");
    b.dates("D7:E16");
    b.percent("G7:G16");
    b.center("A7:A16");
    b.center("F7:H16");
    b.run("home.conditionalFormat", json!({"range": "G7:G16", "rule": {"type": "dataBar", "color": "#9BC2E6"}}));
    b.colour_when("F7:F16", "$F7=\"Xong\"", GREEN);
    b.colour_when("H7:H16", "AND(ISNUMBER($H7),$H7<0)", RED);
    b.colour_when("H7:H16", "AND(ISNUMBER($H7),$H7>=0,$H7<=3)", YELLOW);
    b.grid("A6:I16");
    b.note("A18", "Chọn trạng thái trong danh sách. Ô đỏ là việc quá hạn, ô vàng là còn từ 3 ngày trở xuống.");
    b.font("A1:I18");
    b.title_size("A1:I1");
    b.widths(&[("A:A", 40), ("B:B", 230), ("C:C", 140), ("D:F", 95), ("G:H", 80), ("I:I", 160)]);
    b.landscape();
    b.run("view.freezePanes", json!({"cell": "A7"}));
}

pub(super) fn stock(b: &mut Build) {
    b.company();
    b.title("A5:K5", "BẢNG TỔNG HỢP NHẬP – XUẤT – TỒN");
    b.values("A6", json!([["Kho: [Tên kho]   Tháng … năm 20…"]]));
    b.header(
        "A8",
        "A8:K8",
        &["Mã hàng", "Tên hàng", "Đơn vị", "Tồn đầu", "Nhập", "Xuất", "Tồn cuối", "Đơn giá vốn", "Giá trị tồn", "Tồn tối thiểu", "Cảnh báo"],
    );
    let rows = [
        ("HH001", "Giấy A4 70gsm", "Ram", 120, 200, 260, 68_000, 50),
        ("HH002", "Hộp mực in", "Hộp", 25, 10, 28, 610_000, 10),
        ("HH003", "Bút bi xanh", "Cây", 300, 500, 420, 3_200, 200),
        ("HH004", "Sổ tay A5", "Quyển", 80, 0, 80, 21_000, 20),
    ];
    for r in 9..=16usize {
        if let Some((code, name, unit, open, more, less, price, least)) = rows.get(r - 9) {
            b.values(&format!("A{r}"), json!([[code, name, unit, open, more, less]]));
            b.values(&format!("H{r}"), json!([[price]]));
            b.values(&format!("J{r}"), json!([[least]]));
        }
        b.formula(&format!("G{r}"), &format!("=IF(A{r}=\"\",\"\",D{r}+E{r}-F{r})"));
        b.formula(&format!("I{r}"), &format!("=IF(A{r}=\"\",\"\",G{r}*H{r})"));
        b.formula(&format!("K{r}"), &format!("=IF(A{r}=\"\",\"\",IF(G{r}<=0,\"Hết hàng\",IF(G{r}<J{r},\"Cần nhập\",\"Đủ\")))"));
    }
    b.values("A17", json!([["Cộng giá trị tồn"]]));
    b.run("home.mergeCenter", json!({"range": "A17:H17"}));
    b.formula("I17", "=SUM(I9:I16)");
    b.bold("A17:K17");
    b.money("D9:J17");
    b.center("A9:A16");
    b.center("C9:C16");
    b.center("K9:K16");
    b.colour_when("K9:K16", "$K9=\"Hết hàng\"", RED);
    b.colour_when("K9:K16", "$K9=\"Cần nhập\"", YELLOW);
    b.grid("A8:K17");
    b.signatures(19, &[("B", "Thủ kho"), ("I", "Kế toán")]);
    b.font("A1:K21");
    b.title_size("A5:K5");
    b.widths(&[("A:A", 80), ("B:B", 190), ("C:G", 75), ("H:I", 110), ("J:K", 90)]);
    b.landscape();
}

pub(super) fn budget(b: &mut Build) {
    b.title("A1:F1", "NGÂN SÁCH THÁNG … NĂM 20…");
    b.values("A2", json!([["Bộ phận: [Tên phòng, ban]"]]));
    b.header("A4", "A4:F4", &["Khoản mục", "Kế hoạch", "Thực chi", "Còn lại", "Đã dùng", "Ghi chú"]);
    let rows = [
        ("Lương, phụ cấp", 80_000_000, 78_500_000),
        ("Thuê văn phòng", 25_000_000, 25_000_000),
        ("Điện, nước, internet", 6_000_000, 6_700_000),
        ("Tiếp thị, quảng cáo", 20_000_000, 14_300_000),
        ("Công tác phí", 8_000_000, 5_200_000),
        ("Văn phòng phẩm", 3_000_000, 1_900_000),
        ("Khác", 5_000_000, 900_000),
    ];
    for (i, (what, plan, spent)) in rows.iter().enumerate() {
        b.values(&format!("A{}", 5 + i), json!([[what, plan, spent]]));
    }
    b.values("A12", json!([["Tổng cộng"]]));
    b.formula("B12", "=SUM(B5:B11)");
    b.formula("C12", "=SUM(C5:C11)");
    for r in 5..=12 {
        b.formula(&format!("D{r}"), &format!("=B{r}-C{r}"));
        b.formula(&format!("E{r}"), &format!("=IF(B{r}=0,0,C{r}/B{r})"));
    }
    b.bold("A12:F12");
    b.money("B5:D12");
    b.percent("E5:E12");
    b.run("home.conditionalFormat", json!({"range": "E5:E11", "rule": {"type": "dataBar", "color": "#9BC2E6"}}));
    b.colour_when("D5:D12", "$D5<0", RED);
    b.grid("A4:F12");
    b.note("A14", "Ô đỏ là khoản đã chi vượt kế hoạch.");
    b.font("A1:F14");
    b.title_size("A1:F1");
    b.widths(&[("A:A", 190), ("B:D", 115), ("E:E", 90), ("F:F", 150)]);
    b.landscape();
    b.chart("bar", "A4:C11", "Kế hoạch và thực chi", "H4");
}

pub(super) fn household(b: &mut Build) {
    b.title("A1:D1", "THU CHI GIA ĐÌNH THÁNG …/20…");
    b.header("A3", "A3:D3", &["Khoản thu", "Dự kiến", "Thực tế", "Ghi chú"]);
    b.values("A4", json!([["Lương", 25_000_000, 25_000_000], ["Thu nhập khác", 3_000_000, 2_500_000], ["Tổng thu"]]));
    b.header("A8", "A8:D8", &["Khoản chi", "Dự kiến", "Thực tế", "Ghi chú"]);
    b.values(
        "A9",
        json!([
            ["Tiền nhà, điện, nước", 7_000_000, 7_200_000],
            ["Ăn uống", 7_500_000, 8_100_000],
            ["Học phí, con cái", 4_000_000, 4_000_000],
            ["Đi lại", 1_500_000, 1_300_000],
            ["Sức khỏe", 1_000_000, 400_000],
            ["Mua sắm, giải trí", 2_000_000, 1_800_000],
            ["Khác", 1_000_000, 600_000],
            ["Tổng chi"]
        ]),
    );
    for c in ["B", "C"] {
        b.formula(&format!("{c}6"), &format!("=SUM({c}4:{c}5)"));
        b.formula(&format!("{c}16"), &format!("=SUM({c}9:{c}15)"));
        b.formula(&format!("{c}18"), &format!("={c}6-{c}16"));
    }
    b.values("A18", json!([["Để dành được"]]));
    for r in ["A6:D6", "A16:D16", "A18:D18"] {
        b.bold(r);
    }
    b.money("B4:C18");
    b.colour_when("C9:C15", "$C9>$B9", RED);
    b.colour_when("B18:C18", "B18<0", RED);
    b.grid("A3:D6");
    b.grid("A8:D16");
    b.grid("A18:D18");
    b.note("A20", "Ô đỏ là khoản chi nhiều hơn dự kiến.");
    b.font("A1:D20");
    b.title_size("A1:D1");
    b.widths(&[("A:A", 190), ("B:C", 115), ("D:D", 170)]);
    b.landscape();
    b.chart("bar", "A8:C15", "Dự kiến và thực tế", "F3");
}

pub(super) fn week(b: &mut Build) {
    b.title("A1:F1", "LỊCH CÔNG TÁC TUẦN");
    b.values("A3", json!([["Tuần bắt đầu từ (thứ Hai):"]]));
    b.formula("C3", "=DATE(2027,1,4)");
    b.run("home.numberFormat", json!({"range": "C3", "code": "dd/mm/yyyy"}));
    b.bold("C3");
    b.header("A5", "A5:F5", &["Thứ", "Ngày", "Buổi sáng", "Buổi chiều", "Địa điểm", "Người thực hiện"]);
    for (i, day) in ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"].iter().enumerate() {
        let r = 6 + i;
        b.values(&format!("A{r}"), json!([[day]]));
        b.formula(&format!("B{r}"), &format!("=$C$3+{i}"));
    }
    b.values("C6", json!([["08:00 Họp giao ban", "14:00 [Nội dung]", "Phòng họp", "[Người chủ trì]"]]));
    b.values("C8", json!([["[Giờ, nội dung]", "[Giờ, nội dung]", "[Địa điểm]", "[Người thực hiện]"]]));
    b.dates("B6:B11");
    b.bold("A6:A11");
    b.run("home.wrapText", json!({"range": "C6:F11", "on": true}));
    b.run("home.alignMiddle", json!({"range": "A6:F11"}));
    b.run("home.rowHeight", json!({"rows": "6:11", "height": 48}));
    b.colour_when("A6:F11", "$B6=TODAY()", YELLOW);
    b.grid("A5:F11");
    b.note("A13", "Đổi ngày ở ô C3 thì cả tuần đổi theo. Dòng vàng là hôm nay.");
    b.font("A1:F13");
    b.title_size("A1:F1");
    b.widths(&[("A:B", 90), ("C:D", 220), ("E:F", 140)]);
    b.landscape();
}

pub(super) fn marks(b: &mut Build) {
    b.title("A1:J1", "BẢNG ĐIỂM MÔN … HỌC KỲ …");
    b.values("A2", json!([["Lớp: [Tên lớp]   Giáo viên: [Họ và tên]   Năm học: 20… – 20…"]]));
    b.header(
        "A4",
        "A4:J4",
        &["STT", "Họ và tên", "Thường xuyên 1", "Thường xuyên 2", "Giữa kỳ (×2)", "Cuối kỳ (×3)", "Trung bình", "Xếp loại", "Thứ hạng", "Nhận xét"],
    );
    let rows = [
        ("Nguyễn Văn An", 8.0, 9.0, 8.5, 9.0),
        ("Trần Thị Bình", 7.0, 6.5, 7.0, 7.5),
        ("Lê Minh Châu", 9.5, 9.0, 9.0, 9.5),
        ("Phạm Quốc Dũng", 5.0, 4.5, 5.0, 4.0),
    ];
    for r in 5..=19usize {
        b.values(&format!("A{r}"), json!([[r - 4]]));
        if let Some((name, a, c, mid, last)) = rows.get(r - 5) {
            b.values(&format!("B{r}"), json!([[name, a, c, mid, last]]));
        }
        b.formula(&format!("G{r}"), &format!("=IF(COUNT(C{r}:F{r})<4,\"\",ROUND((C{r}+D{r}+E{r}*2+F{r}*3)/7,1))"));
        b.formula(&format!("H{r}"), &format!("=IF(G{r}=\"\",\"\",IF(G{r}>=8,\"Tốt\",IF(G{r}>=6.5,\"Khá\",IF(G{r}>=5,\"Đạt\",\"Chưa đạt\"))))"));
        b.formula(&format!("I{r}"), &format!("=IF(G{r}=\"\",\"\",RANK(G{r},$G$5:$G$19))"));
    }
    b.values("A20", json!([["Trung bình lớp"]]));
    b.run("home.mergeCenter", json!({"range": "A20:B20"}));
    for c in ["C", "D", "E", "F", "G"] {
        b.formula(&format!("{c}20"), &format!("=IF(COUNT({c}5:{c}19)=0,\"\",AVERAGE({c}5:{c}19))"));
    }
    b.bold("A20:J20");
    b.run("home.numberFormat", json!({"range": "C5:G20", "code": "0.0"}));
    b.center("A5:A19");
    b.center("C5:I20");
    b.run(
        "data.validation",
        json!({"range": "C5:F19", "type": "decimal", "operator": "between", "formula1": "0", "formula2": "10",
               "errorTitle": "Điểm chưa đúng", "errorMessage": "Điểm từ 0 đến 10."}),
    );
    b.colour_when("H5:H19", "$H5=\"Chưa đạt\"", RED);
    b.colour_when("H5:H19", "$H5=\"Tốt\"", GREEN);
    b.grid("A4:J20");
    b.note("A22", "Trung bình = (hai điểm thường xuyên + giữa kỳ × 2 + cuối kỳ × 3) : 7. Đổi công thức nếu trường tính khác.");
    b.font("A1:J22");
    b.title_size("A1:J1");
    b.widths(&[("A:A", 40), ("B:B", 180), ("C:F", 95), ("G:I", 80), ("J:J", 180)]);
    b.landscape();
    b.run("view.freezePanes", json!({"cell": "A5"}));
}
