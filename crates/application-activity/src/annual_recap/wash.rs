use std::collections::HashSet;

use vrcx_0_contracts::annual_recap::AnnualRecapView;

use super::moments::MIN_FRIEND_BURST;

pub(super) fn hide_former_friends(view: &mut AnnualRecapView, hidden: &HashSet<String>) {
    if hidden.is_empty() {
        return;
    }
    let gone = |user_id: &str| hidden.contains(user_id);
    let clear = |player_ids: &[String]| !player_ids.iter().any(|id| gone(id));

    let people = &mut view.people;
    let listed = people.new_friend_people.len();
    people
        .new_friend_people
        .retain(|person| !gone(&person.user_id));
    people.new_friends -= (listed - people.new_friend_people.len()) as i64;
    people
        .companions
        .retain(|companion| !gone(&companion.user_id));
    people
        .frequent
        .retain(|companion| !gone(&companion.user_id));
    people.regulars.retain(|person| !gone(&person.user_id));
    let lead = people
        .companions
        .first()
        .map(|companion| companion.user_id.clone());
    people.first_met = people
        .first_met
        .take()
        .filter(|met| lead.as_deref() == Some(met.user_id.as_str()));

    let moments = &mut view.moments;
    moments.duo_day = moments
        .duo_day
        .take()
        .filter(|duo| !gone(&duo.person.user_id));
    moments.companion_day = moments
        .companion_day
        .take()
        .filter(|day| !gone(&day.user_id));
    moments.reunion = moments
        .reunion
        .take()
        .filter(|reunion| !gone(&reunion.user_id));
    moments.friend_burst = moments.friend_burst.take().and_then(|mut burst| {
        let listed = burst.people.len();
        burst.people.retain(|person| !gone(&person.user_id));
        burst.count -= (listed - burst.people.len()) as i64;
        burst.met_count = burst.met_count.min(burst.count);
        (burst.count >= MIN_FRIEND_BURST).then_some(burst)
    });

    if let Some(day) = view.highlight_day.as_mut() {
        day.photos.retain(|photo| clear(&photo.player_ids));
    }
    view.photo_reel.retain(|photo| clear(&photo.player_ids));
    if let Some(months) = view.photo_months.as_mut() {
        months.photos.retain(|photo| clear(&photo.player_ids));
    }
    view.favorite_photos
        .retain(|photo| clear(&photo.player_ids));
    view.first_photo = view
        .first_photo
        .take()
        .filter(|photo| clear(&photo.player_ids));
}

pub(super) fn hide_unreadable_photos(view: &mut AnnualRecapView, readable: impl Fn(&str) -> bool) {
    if let Some(day) = view.highlight_day.as_mut() {
        day.photos.retain(|photo| readable(&photo.path));
    }
    view.photo_reel.retain(|photo| readable(&photo.path));
    if let Some(months) = view.photo_months.as_mut() {
        months.photos.retain(|photo| readable(&photo.path));
    }
    view.favorite_photos.retain(|photo| readable(&photo.path));
    view.first_photo = view
        .first_photo
        .take()
        .filter(|photo| readable(&photo.path));
}
