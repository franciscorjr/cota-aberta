use laravel::db::{self, Transaction, values};
use laravel::time::civil::Date;

/// Monthly cents from February 2023 to February 2026, and since March 2026.
const QUOTAS: [(&str, i64, i64); 27] = [
    ("AC", 5_042_626, 5_735_987),
    ("AL", 4_673_790, 5_316_436),
    ("AM", 4_936_392, 5_615_146),
    ("AP", 4_916_858, 5_592_926),
    ("BA", 4_480_465, 5_096_529),
    ("CE", 4_824_557, 5_487_934),
    ("DF", 3_658_246, 4_161_255),
    ("ES", 4_321_771, 4_916_015),
    ("GO", 4_130_086, 4_697_973),
    ("MA", 4_794_549, 5_453_799),
    ("MG", 4_188_651, 4_764_591),
    ("MS", 4_633_664, 5_270_793),
    ("MT", 4_522_183, 5_143_983),
    ("PA", 4_802_125, 5_462_417),
    ("PB", 4_782_636, 5_440_248),
    ("PE", 4_747_060, 5_399_781),
    ("PI", 4_676_557, 5_319_584),
    ("PR", 4_466_566, 5_080_719),
    ("RJ", 4_155_377, 4_726_741),
    ("RN", 4_852_579, 5_519_809),
    ("RO", 4_946_629, 5_626_790),
    ("RR", 5_140_633, 5_847_470),
    ("RS", 4_666_970, 5_308_678),
    ("SC", 4_567_158, 5_195_142),
    ("SE", 4_593_306, 5_224_886),
    ("SP", 4_283_733, 4_872_746),
    ("TO", 4_529_741, 5_152_580),
];

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("base_quotas", |table| {
            table.text("state");
            table.big_integer("monthly_cents");
            table.date("valid_from");
            table.date("valid_until").nullable();

            table.primary(["state", "valid_from"]);
        })
        .await?;

    let (first_from, first_until) = ("2023-02-01".parse::<Date>()?, "2026-02-28".parse::<Date>()?);
    let second_from: Date = "2026-03-01".parse()?;
    let rows: Vec<_> = QUOTAS
        .into_iter()
        .flat_map(|(state, first, second)| {
            [
                (state, first, first_from, Some(first_until)),
                (state, second, second_from, None),
            ]
        })
        .map(|(state, monthly_cents, valid_from, valid_until)| {
            values! {
                state: state,
                monthly_cents: monthly_cents,
                valid_from: valid_from,
                valid_until: valid_until,
            }
        })
        .collect();
    db::table("base_quotas").insert(rows).await?;

    Ok(())
}
