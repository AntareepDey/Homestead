//! M4 exit check: a 30-day Realistic run fed real Open-Meteo hours (London, January 2025, fetched the way the
//! game worker does: 7-day chunks of 10 variables) must follow that weather hour by hour, and the lot must respond to it.
use homestead::sim::*;

fn fixture() -> Vec<[f32; 10]> {
    let j: serde_json::Value = serde_json::from_str(include_str!("fixtures/openmeteo_london_2025-01.json")).unwrap();
    let h = &j["hourly"];
    let col = |k: &str, s: f32| -> Vec<f32> { h[k].as_array().unwrap().iter().map(|v| v.as_f64().map_or(f32::NAN, |x| x as f32 * s)).collect() };
    let c = [
        col("temperature_2m", 1.0), col("precipitation", 1.0), col("relative_humidity_2m", 0.01), col("cloud_cover", 0.01), col("wind_speed_10m", 1.0),
        col("wind_gusts_10m", 1.0), col("et0_fao_evapotranspiration", 1.0), col("wind_direction_10m", 1.0), col("soil_temperature_0cm", 1.0), col("weather_code", 1.0),
    ];
    (0..c[0].len()).map(|i| std::array::from_fn(|k| c[k][i])).collect()
}

#[test]
fn thirty_day_realistic_run_matches_real_weather() {
    let data = fixture();
    let day0: i64 = 20089; // 2025-01-01
    let mut w = World::new(NewGame { seed: 11, mode: 0, preset: 0, lat: 51.51, lon: -0.13, city: "London".into(), start_min: day0 as f64 * 1440.0 });
    let mut fetched_until = -1i64;
    let (mut snow_days_real, mut snow_days_sim, mut wet_ok, mut wet_n, mut frost_ok, mut frost_n) = (0, 0, 0, 0, 0, 0);
    for d in 0..30i64 {
        let day = day0 + d;
        for hr in 0..24i64 {
            let hour = day * 24 + hr;
            if hour >= fetched_until - 24 {
                // the worker fetches the next 7 days whenever fewer than 24 fetched hours remain
                let i0 = (hour - day0 * 24) as usize / 24 * 24;
                let chunk: Vec<f32> = data[i0.min(data.len())..(i0 + 168).min(data.len())].iter().flatten().copied().collect();
                w.weather.set_real((day0 * 24) + i0 as i64, &chunk);
                fetched_until = day0 * 24 + (i0 + 168).min(data.len()) as i64;
            }
            w.advance_to(hour as f64 * 60.0 + 59.0, 10.0);
            let real = data[(hour - day0 * 24) as usize];
            let h = w.weather.at(hour as f64 * 60.0 + 0.5);
            assert!((h.t - real[0]).abs() < 0.2 && (h.rain - real[1]).abs() < 1e-4 && (h.wind - real[4]).abs() < 0.2, "hour {hour}: sim {h:?} vs real {real:?}");
            assert_eq!(h.code, real[9], "weather code");
            if real[1] > 0.3 && real[0] > 1.0 {
                wet_n += 1;
                wet_ok += (w.wet > 0.3) as i32;
            }
            if hr == 7 && real[0] < -1.0 && real[3] < 0.5 {
                frost_n += 1;
                frost_ok += (w.env.frost > 0.2) as i32;
            }
        }
        let (tmin, tmax, rain, _, snow) = w.weather.day_summary(day).unwrap();
        let rd = &data[(d * 24) as usize..(d * 24 + 24) as usize];
        assert!((rain - rd.iter().map(|h| h[1]).sum::<f32>()).abs() < 1e-3);
        assert!((tmin - rd.iter().map(|h| h[0]).fold(f32::MAX, f32::min)).abs() < 1e-3 && (tmax - rd.iter().map(|h| h[0]).fold(f32::MIN, f32::max)).abs() < 1e-3);
        snow_days_real += (snow > 1.0) as i32;
        snow_days_sim += (w.snow > 0.3) as i32;
        println!("{} tmin {tmin:5.1} tmax {tmax:5.1} rain {rain:5.1} snow {snow:4.1} | sim wet {:.2} snow {:.1} cm frost {:.2} moisture {:.2}", civil(day).2, w.wet, w.snow, w.env.frost, w.moisture);
    }
    println!("wet {wet_ok}/{wet_n} frost {frost_ok}/{frost_n} snow days real {snow_days_real} sim {snow_days_sim}");
    assert!(wet_ok as f32 >= wet_n as f32 * 0.9, "surfaces wet while it rains");
    assert!(frost_n == 0 || frost_ok as f32 >= frost_n as f32 * 0.7, "rime on cold clear mornings");
    assert!(snow_days_real == 0 || snow_days_sim > 0, "snow that fell in the data lies on the lot");
}
