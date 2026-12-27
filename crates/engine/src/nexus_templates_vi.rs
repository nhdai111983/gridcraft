//! NexusOffice (W1.3): Vietnamese office spreadsheets — payroll, timesheet, quotation, debt
//! ledger, sales slip and cash book, and
//! those of [`plan`]. Built by replaying commands like the samples (`sample.rs`),
//! with working formulas: amounts in words come from `DOCSO`. The wording is our own; places to
//! fill in are `[IN CAPITALS]` or dotted (`…`). `file.new {"sample": "vi.…"}` opens one, and
//! `file.templatesVi` lists them.

use gridcraft_model::Workbook;
use serde_json::{Value, json};

use crate::{DocState, Session};

/// One template of the gallery.
#[derive(Clone, Copy, Debug)]
pub struct TemplateInfo {
    /// The `file.new` sample name.
    pub id: &'static str,
    /// Its name, as the gallery shows it (also the sheet's name).
    pub name: &'static str,
    /// The gallery group.
    pub group: &'static str,
    /// Words people search for it by, without marks.
    pub keywords: &'static str,
}

const STAFF: &str = "Nhân sự";
const SALES: &str = "Bán hàng, kế toán";
const PLAN: &str = "Kế hoạch, theo dõi";

/// The templates, in gallery order.
pub const CATALOG: [TemplateInfo; 12] = [
    TemplateInfo { id: "vi.bangluong", name: "Bảng lương", group: STAFF, keywords: "bang luong tien luong bhxh thuc linh" },
    TemplateInfo { id: "vi.chamcong", name: "Bảng chấm công", group: STAFF, keywords: "bang cham cong ngay cong nghi phep" },
    TemplateInfo { id: "vi.baogia", name: "Báo giá", group: SALES, keywords: "bao gia bang gia vat" },
    TemplateInfo { id: "vi.congno", name: "Công nợ khách hàng", group: SALES, keywords: "cong no khach hang qua han thu tien" },
    TemplateInfo { id: "vi.phieubanhang", name: "Phiếu bán hàng", group: SALES, keywords: "phieu ban hang hoa don le" },
    TemplateInfo { id: "vi.sothuchi", name: "Sổ thu chi", group: SALES, keywords: "so thu chi quy tien mat" },
    TemplateInfo { id: "vi.tonkho", name: "Nhập xuất tồn kho", group: SALES, keywords: "nhap xuat ton kho hang hoa thu kho" },
    TemplateInfo { id: "vi.congviec", name: "Theo dõi công việc", group: PLAN, keywords: "theo doi cong viec tien do du an han" },
    TemplateInfo { id: "vi.ngansach", name: "Ngân sách tháng", group: PLAN, keywords: "ngan sach ke hoach chi phi thuc chi" },
    TemplateInfo { id: "vi.lichtuan", name: "Lịch công tác tuần", group: PLAN, keywords: "lich cong tac tuan lam viec" },
    TemplateInfo { id: "vi.chitieu", name: "Thu chi gia đình", group: PLAN, keywords: "thu chi gia dinh chi tieu tiet kiem" },
    TemplateInfo { id: "vi.bangdiem", name: "Bảng điểm lớp", group: PLAN, keywords: "bang diem hoc sinh lop giao vien xep loai" },
];

/// The title a template's workbook opens with, or `None` for a name that isn't one.
pub fn title(name: &str) -> Option<&'static str> {
    CATALOG.iter().find(|t| t.id == name).map(|t| t.name)
}

/// The workbook of template `name`, or `None` for a name that isn't one (or a step that failed).
pub fn build(name: &str) -> Option<Workbook> {
    let info = CATALOG.iter().find(|t| t.id == name)?;
    let mut wb = Workbook::new();
    if let Some(sh) = wb.sheet_mut(0) {
        sh.name = info.name.into();
    }
    let mut s = Session::new();
    s.add_document(DocState::new(wb, None, info.name.into(), crate::Trust::Local));
    let mut b = Build { s: &mut s, ok: true };
    match name {
        "vi.bangluong" => payroll(&mut b),
        "vi.chamcong" => timesheet(&mut b),
        "vi.baogia" => quotation(&mut b),
        "vi.congno" => debts(&mut b),
        "vi.phieubanhang" => sales_slip(&mut b),
        "vi.sothuchi" => cash_book(&mut b),
        "vi.tonkho" => plan::stock(&mut b),
        "vi.congviec" => plan::tasks(&mut b),
        "vi.ngansach" => plan::budget(&mut b),
        "vi.lichtuan" => plan::week(&mut b),
        "vi.chitieu" => plan::household(&mut b),
        "vi.bangdiem" => plan::marks(&mut b),
        _ => return None,
    }
    if !b.ok {
        return None;
    }
    let mut wb = (*s.doc().ok()?.wb).clone();
    wb.set_active_sheet(0);
    if let Some(sh) = wb.sheet_mut(0) {
        sh.view_active = gridcraft_core::CellRef::default();
    }
    Some(wb)
}

mod plan;

/// Replays commands, remembering whether one failed.
struct Build<'a> {
    s: &'a mut Session,
    ok: bool,
}

impl Build<'_> {
    fn run(&mut self, id: &str, p: Value) {
        if !self.ok {
            return;
        }
        if let Err(e) = self.s.execute(id, p) {
            log::warn!("template: {id} failed: {e}");
            self.ok = false;
        }
    }
    fn values(&mut self, at: &str, rows: Value) {
        self.run("range.setValues", json!({"range": at, "values": rows}));
    }
    fn formula(&mut self, cell: &str, input: &str) {
        self.run("cell.set", json!({"cell": cell, "input": input}));
    }
    fn bold(&mut self, range: &str) {
        self.run("home.bold", json!({"range": range, "on": true}));
    }
    fn italic(&mut self, range: &str) {
        self.run("home.italic", json!({"range": range, "on": true}));
    }
    fn center(&mut self, range: &str) {
        // `on`: without it a centred A1 (the active cell) turns the others back.
        self.run("home.alignCenter", json!({"range": range, "on": true}));
    }
    fn money(&mut self, range: &str) {
        self.run("home.numberFormat", json!({"range": range, "code": "#,##0"}));
    }
    fn grid(&mut self, range: &str) {
        self.run("home.borders", json!({"range": range, "preset": "all", "style": "thin"}));
    }
    fn widths(&mut self, cols: &[(&str, u32)]) {
        for (c, w) in cols {
            self.run("home.columnWidth", json!({"cols": c, "width": w}));
        }
    }
    /// The whole sheet in Times New Roman 12, the way Vietnamese office documents are set.
    fn font(&mut self, range: &str) {
        self.run("home.fontName", json!({"range": range, "name": "Times New Roman"}));
        self.run("home.fontSize", json!({"range": range, "size": 12}));
    }
    /// The company lines at the top left.
    fn company(&mut self) {
        self.values(
            "A1",
            json!([["[TÊN CÔNG TY]"], ["Địa chỉ: [Số nhà, đường, phường/xã, tỉnh/thành phố]"], ["Mã số thuế: …………   Điện thoại: …………"]]),
        );
        self.bold("A1");
    }
    /// A title across `range`: merged, centred, bold, 14 pt.
    fn title(&mut self, range: &str, text: &str) {
        let first = range.split(':').next().unwrap_or(range).to_string();
        self.values(&first, json!([[text]]));
        self.run("home.mergeCenter", json!({"range": range}));
        self.bold(range);
        self.run("home.fontSize", json!({"range": range, "size": 14}));
    }
    /// A header row: bold, tinted, centred, wrapped, boxed.
    fn header(&mut self, at: &str, range: &str, names: &[&str]) {
        self.values(at, json!([names]));
        self.bold(range);
        self.center(range);
        self.run("home.alignMiddle", json!({"range": range}));
        self.run("home.wrapText", json!({"range": range, "on": true}));
        self.run("home.fillColor", json!({"range": range, "color": "#DDEBF7"}));
    }
    /// Signatures: each (column, role) gets the role in bold and "(Ký, họ tên)" under it.
    fn signatures(&mut self, row: u32, who: &[(&str, &str)]) {
        for (col, role) in who {
            let (a, b) = (format!("{col}{row}"), format!("{col}{}", row + 1));
            self.values(&a, json!([[role], ["(Ký, họ tên)"]]));
            self.bold(&a);
            self.italic(&b);
            self.center(&format!("{a}:{b}"));
        }
    }
}

fn payroll(b: &mut Build) {
    b.company();
    b.title("A5:L5", "BẢNG THANH TOÁN TIỀN LƯƠNG THÁNG … NĂM 20…");
    b.values("A6", json!([["Ngày công chuẩn của tháng:", null, 26]]));
    b.header(
        "A8",
        "A8:L8",
        &[
            "STT",
            "Họ và tên",
            "Chức vụ",
            "Lương cơ bản",
            "Ngày công",
            "Phụ cấp",
            "Tổng thu nhập",
            "BHXH (8%)",
            "BHYT (1,5%)",
            "BHTN (1%)",
            "Thực lĩnh",
            "Ký nhận",
        ],
    );
    let people = [
        ("Nguyễn Văn A", "Trưởng phòng", 12_000_000, 26, 1_000_000),
        ("Trần Thị B", "Kế toán", 9_000_000, 26, 500_000),
        ("Lê Văn C", "Nhân viên kinh doanh", 7_500_000, 24, 500_000),
        ("Phạm Thị D", "Nhân viên văn phòng", 7_000_000, 25, 300_000),
        ("[Họ và tên]", "[Chức vụ]", 0, 0, 0),
    ];
    for (i, (name, role, base, days, extra)) in people.iter().enumerate() {
        let r = 9 + i;
        b.values(&format!("A{r}"), json!([[i + 1, name, role, base, days, extra]]));
        b.formula(&format!("G{r}"), &format!("=ROUND(D{r}/$C$6*E{r},0)+F{r}"));
        b.formula(&format!("H{r}"), &format!("=ROUND(D{r}*0.08,0)"));
        b.formula(&format!("I{r}"), &format!("=ROUND(D{r}*0.015,0)"));
        b.formula(&format!("J{r}"), &format!("=ROUND(D{r}*0.01,0)"));
        b.formula(&format!("K{r}"), &format!("=G{r}-H{r}-I{r}-J{r}"));
    }
    b.values("A14", json!([["Cộng"]]));
    b.run("home.mergeCenter", json!({"range": "A14:C14"}));
    for c in ["D", "F", "G", "H", "I", "J", "K"] {
        b.formula(&format!("{c}14"), &format!("=SUM({c}9:{c}13)"));
    }
    b.bold("A14:L14");
    b.money("D9:D14");
    b.money("F9:K14");
    b.center("A9:A13");
    b.center("E9:E13");
    b.grid("A8:L14");
    b.values("A16", json!([["Tổng số tiền thực lĩnh bằng chữ:"]]));
    b.formula("D16", "=DOCSO(K14)");
    b.italic("D16");
    b.signatures(18, &[("B", "Người lập biểu"), ("F", "Kế toán trưởng"), ("J", "Giám đốc")]);
    b.font("A1:L20");
    b.title_size("A5:L5");
    b.widths(&[("A:A", 40), ("B:B", 150), ("C:C", 170), ("D:K", 100), ("E:E", 70), ("L:L", 80)]);
}

fn timesheet(b: &mut Build) {
    b.company();
    b.title("A5:AJ5", "BẢNG CHẤM CÔNG THÁNG … NĂM 20…");
    let mut names: Vec<String> = vec!["STT".into(), "Họ và tên".into()];
    names.extend((1..=31).map(|d| d.to_string()));
    names.extend(["Số công".into(), "Nghỉ phép".into()]);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    b.header("A7", "A7:AI7", &refs);
    let people = ["Nguyễn Văn A", "Trần Thị B", "Lê Văn C", "Phạm Thị D", "[Họ và tên]"];
    for (i, name) in people.iter().enumerate() {
        let r = 8 + i;
        let mut row: Vec<Value> = vec![json!(i + 1), json!(name)];
        for d in 1..=31u32 {
            let mark = if name.starts_with('[') || d % 7 == 0 {
                ""
            } else if d == 10 + i as u32 {
                "P"
            } else if d == 15 && i == 2 {
                "/"
            } else {
                "x"
            };
            row.push(json!(mark));
        }
        b.values(&format!("A{r}"), json!([row]));
        b.formula(&format!("AH{r}"), &format!("=COUNTIF(C{r}:AG{r},\"x\")+COUNTIF(C{r}:AG{r},\"/\")/2"));
        b.formula(&format!("AI{r}"), &format!("=COUNTIF(C{r}:AG{r},\"P\")"));
    }
    b.center("A8:A12");
    b.center("C8:AI12");
    b.grid("A7:AI12");
    b.values("A14", json!([["Ký hiệu: x = đủ công; / = nửa công; P = nghỉ phép; Ô = nghỉ ốm; để trống = không làm."]]));
    b.italic("A14");
    b.signatures(16, &[("B", "Người chấm công"), ("P", "Phụ trách bộ phận"), ("AD", "Giám đốc")]);
    b.font("A1:AJ18");
    b.title_size("A5:AJ5");
    b.widths(&[("A:A", 36), ("B:B", 150), ("C:AG", 26), ("AH:AI", 64)]);
}

/// The goods table of a quotation or sales slip: header at row `top`, `n` lines, the totals and
/// the amount in words under it. Returns the row after the words.
fn goods(b: &mut Build, top: u32, n: u32, vat: bool) -> u32 {
    b.header(&format!("A{top}"), &format!("A{top}:F{top}"), &["STT", "Tên hàng hóa, dịch vụ", "Đơn vị tính", "Số lượng", "Đơn giá", "Thành tiền"]);
    let items = [("Máy in laser A4", "Chiếc", 2, 4_500_000), ("Hộp mực in", "Hộp", 5, 650_000), ("Giấy A4 70gsm", "Ram", 20, 72_000)];
    let first = top + 1;
    let last = top + n;
    for i in 0..n {
        let r = first + i;
        match items.get(i as usize) {
            Some((what, unit, qty, price)) => b.values(&format!("A{r}"), json!([[i + 1, what, unit, qty, price]])),
            None => b.values(&format!("A{r}"), json!([[i + 1]])),
        }
        b.formula(&format!("F{r}"), &format!("=IF(D{r}=\"\",\"\",D{r}*E{r})"));
    }
    let sum = last + 1;
    b.values(&format!("A{sum}"), json!([["Cộng tiền hàng"]]));
    b.run("home.mergeCenter", json!({"range": format!("A{sum}:E{sum}")}));
    b.formula(&format!("F{sum}"), &format!("=SUM(F{first}:F{last})"));
    let mut total = sum;
    if vat {
        let tax = sum + 1;
        total = sum + 2;
        b.values(&format!("A{tax}"), json!([["Thuế GTGT", null, null, null, 0.1]]));
        b.run("home.mergeCenter", json!({"range": format!("A{tax}:D{tax}")}));
        b.formula(&format!("F{tax}"), &format!("=ROUND(F{sum}*E{tax},0)"));
        b.values(&format!("A{total}"), json!([["Tổng cộng thanh toán"]]));
        b.run("home.mergeCenter", json!({"range": format!("A{total}:E{total}")}));
        b.formula(&format!("F{total}"), &format!("=F{sum}+F{tax}"));
    }
    b.bold(&format!("A{sum}:F{total}"));
    b.money(&format!("D{first}:F{total}"));
    if vat {
        // After the amounts' format, which covers the row: the rate showed as "0".
        b.run("home.numberFormat", json!({"range": format!("E{}", sum + 1), "code": "0%"}));
    }
    b.center(&format!("A{first}:A{last}"));
    b.center(&format!("C{first}:C{last}"));
    b.grid(&format!("A{top}:F{total}"));
    let words = total + 2;
    b.values(&format!("A{words}"), json!([["Số tiền viết bằng chữ:"]]));
    b.formula(&format!("C{words}"), &format!("=DOCSO(F{total})"));
    b.italic(&format!("C{words}"));
    words + 1
}

fn quotation(b: &mut Build) {
    b.company();
    b.title("A5:F5", "BẢNG BÁO GIÁ");
    b.values("A6", json!([["Số: ……/BG"], ["Kính gửi: [Tên khách hàng]"], ["Chúng tôi trân trọng gửi Quý khách bảng báo giá như sau:"]]));
    let next = goods(b, 10, 5, true);
    b.values(
        &format!("A{}", next + 1),
        json!([["Ghi chú: giá đã gồm chi phí giao hàng trong nội thành; báo giá có hiệu lực 30 ngày kể từ ngày lập."]]),
    );
    b.italic(&format!("A{}", next + 1));
    let sign = next + 3;
    b.values(&format!("E{}", sign - 1), json!([["[Địa danh], ngày … tháng … năm 20…"]]));
    b.italic(&format!("E{}", sign - 1));
    b.signatures(sign, &[("B", "Người lập"), ("E", "Giám đốc")]);
    b.font(&format!("A1:F{}", sign + 2));
    b.title_size("A5:F5");
    b.widths(&[("A:A", 40), ("B:B", 230), ("C:C", 80), ("D:D", 70), ("E:F", 110)]);
}

fn sales_slip(b: &mut Build) {
    b.company();
    b.title("A5:F5", "PHIẾU BÁN HÀNG");
    b.values("A6", json!([["Số: ……   Ngày … tháng … năm 20…"], ["Người mua: [Họ tên người mua]"], ["Địa chỉ: …………………………   Điện thoại: …………"]]));
    let next = goods(b, 10, 5, false);
    b.values(&format!("A{}", next + 1), json!([["Phiếu dùng nội bộ, không thay cho hóa đơn điện tử."]]));
    b.italic(&format!("A{}", next + 1));
    let sign = next + 3;
    b.signatures(sign, &[("B", "Người mua hàng"), ("E", "Người bán hàng")]);
    b.font(&format!("A1:F{}", sign + 2));
    b.title_size("A5:F5");
    b.widths(&[("A:A", 40), ("B:B", 230), ("C:C", 80), ("D:D", 70), ("E:F", 110)]);
}

fn debts(b: &mut Build) {
    b.company();
    b.title("A5:I5", "SỔ THEO DÕI CÔNG NỢ KHÁCH HÀNG");
    b.values("A6", json!([["Kỳ: tháng … năm 20…"]]));
    b.header(
        "A8",
        "A8:I8",
        &["STT", "Khách hàng", "Nợ đầu kỳ", "Phát sinh tăng", "Đã thanh toán", "Nợ cuối kỳ", "Hạn thanh toán", "Số ngày quá hạn", "Ghi chú"],
    );
    let rows = [
        ("Công ty TNHH An Phát", 15_000_000, 32_000_000, 20_000_000, (2027, 1, 15)),
        ("Cửa hàng Minh Tâm", 0, 8_500_000, 8_500_000, (2027, 1, 20)),
        ("Công ty CP Hoàng Long", 42_000_000, 0, 10_000_000, (2026, 11, 30)),
        ("[Tên khách hàng]", 0, 0, 0, (2027, 1, 31)),
    ];
    for (i, (who, open, more, paid, (y, m, d))) in rows.iter().enumerate() {
        let r = 9 + i;
        b.values(&format!("A{r}"), json!([[i + 1, who, open, more, paid]]));
        b.formula(&format!("F{r}"), &format!("=C{r}+D{r}-E{r}"));
        b.formula(&format!("G{r}"), &format!("=DATE({y},{m},{d})"));
        b.formula(&format!("H{r}"), &format!("=IF(AND(F{r}>0,TODAY()>G{r}),TODAY()-G{r},0)"));
    }
    b.values("A13", json!([["Cộng"]]));
    b.run("home.mergeCenter", json!({"range": "A13:B13"}));
    for c in ["C", "D", "E", "F"] {
        b.formula(&format!("{c}13"), &format!("=SUM({c}9:{c}12)"));
    }
    b.bold("A13:I13");
    b.money("C9:F13");
    b.run("home.numberFormat", json!({"range": "G9:G12", "code": "dd/mm/yyyy"}));
    b.center("A9:A12");
    b.center("G9:H12");
    b.grid("A8:I13");
    b.values("A15", json!([["Số ngày quá hạn tự tính theo ngày hôm nay khi khách còn nợ."]]));
    b.italic("A15");
    b.signatures(17, &[("B", "Người lập"), ("F", "Kế toán trưởng")]);
    b.font("A1:I19");
    b.title_size("A5:I5");
    b.widths(&[("A:A", 40), ("B:B", 200), ("C:F", 110), ("G:H", 100), ("I:I", 120)]);
}

fn cash_book(b: &mut Build) {
    b.company();
    b.title("A5:F5", "SỔ THU CHI TIỀN MẶT");
    b.values("A6", json!([["Tháng … năm 20…"]]));
    b.values("E7", json!([["Tồn đầu kỳ:", 5_000_000]]));
    b.bold("E7:F7");
    b.header("A9", "A9:F9", &["Ngày", "Số phiếu", "Diễn giải", "Thu", "Chi", "Tồn quỹ"]);
    let rows = [
        ((2026, 12, 1), "PT01", "Thu tiền bán hàng", 12_500_000, 0),
        ((2026, 12, 2), "PC01", "Mua văn phòng phẩm", 0, 1_250_000),
        ((2026, 12, 5), "PC02", "Tạm ứng công tác", 0, 3_000_000),
        ((2026, 12, 8), "PT02", "Khách hàng trả nợ", 8_500_000, 0),
    ];
    for (i, ((y, m, d), no, what, cash_in, cash_out)) in rows.iter().enumerate() {
        let r = 10 + i;
        b.formula(&format!("A{r}"), &format!("=DATE({y},{m},{d})"));
        b.values(&format!("B{r}"), json!([[no, what, cash_in, cash_out]]));
        let before = if i == 0 { "$F$7".to_string() } else { format!("F{}", r - 1) };
        b.formula(&format!("F{r}"), &format!("={before}+D{r}-E{r}"));
    }
    b.values("A14", json!([["Cộng phát sinh"]]));
    b.run("home.mergeCenter", json!({"range": "A14:C14"}));
    b.formula("D14", "=SUM(D10:D13)");
    b.formula("E14", "=SUM(E10:E13)");
    b.formula("F14", "=F7+D14-E14");
    b.bold("A14:F14");
    b.money("D10:F14");
    b.money("F7");
    b.run("home.numberFormat", json!({"range": "A10:A13", "code": "dd/mm/yyyy"}));
    b.center("A10:B13");
    b.grid("A9:F14");
    b.values("A16", json!([["Tồn cuối kỳ bằng chữ:"]]));
    b.formula("C16", "=DOCSO(F14)");
    b.italic("C16");
    b.signatures(18, &[("B", "Thủ quỹ"), ("E", "Kế toán trưởng")]);
    b.font("A1:F20");
    b.title_size("A5:F5");
    b.widths(&[("A:A", 90), ("B:B", 80), ("C:C", 240), ("D:F", 110)]);
}

impl Build<'_> {
    /// The title keeps its 14 pt after the whole sheet was set in 12.
    fn title_size(&mut self, range: &str) {
        self.run("home.fontSize", json!({"range": range, "size": 14}));
    }
}

#[cfg(test)]
mod tests;
