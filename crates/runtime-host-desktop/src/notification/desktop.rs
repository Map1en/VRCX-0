use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use vrcx_0_application_activity::notification::RenderedNotification;
use vrcx_0_core::location::world_id_from_location;
use vrcx_0_core::vrchat_ids::{is_group_id, is_user_id};

use super::NotificationDeliveryPreferences;
use vrcx_0_contracts::activity::ActivityKind;
use vrcx_0_core::OwnerId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopNotificationAction {
    pub owner_user_id: OwnerId,
    pub target: DesktopNotificationTarget,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DesktopNotificationTarget {
    OpenUserProfile {
        #[serde(rename = "userId")]
        user_id: String,
    },
    OpenGroupProfile {
        #[serde(rename = "groupId")]
        group_id: String,
    },
    OpenLocation {
        location: String,
    },
}

impl DesktopNotificationAction {
    pub fn open_user_profile(owner_user_id: &OwnerId, user_id: &str) -> Option<Self> {
        if !is_user_id(owner_user_id.as_str()) || !is_user_id(user_id) {
            return None;
        }
        Some(Self {
            owner_user_id: owner_user_id.clone(),
            target: DesktopNotificationTarget::OpenUserProfile {
                user_id: user_id.to_string(),
            },
        })
    }

    pub fn open_location(owner_user_id: &OwnerId, location: &str) -> Option<Self> {
        let location = location.trim();
        if !is_user_id(owner_user_id.as_str()) || world_id_from_location(location).is_empty() {
            return None;
        }
        Some(Self {
            owner_user_id: owner_user_id.clone(),
            target: DesktopNotificationTarget::OpenLocation {
                location: location.to_string(),
            },
        })
    }

    pub fn open_group_profile(owner_user_id: &OwnerId, group_id: &str) -> Option<Self> {
        if !is_user_id(owner_user_id.as_str()) || !is_group_id(group_id) {
            return None;
        }
        Some(Self {
            owner_user_id: owner_user_id.clone(),
            target: DesktopNotificationTarget::OpenGroupProfile {
                group_id: group_id.to_string(),
            },
        })
    }
}

pub trait DesktopNotifier: Send + Sync {
    fn show(
        &self,
        title: &str,
        body: Option<&str>,
        image: Option<&str>,
        play_sound: bool,
        attention: bool,
        action: Option<&DesktopNotificationAction>,
    ) -> Result<(), String>;
}

#[derive(Clone, Default)]
pub struct DesktopNotifierSlot {
    inner: Arc<Mutex<Option<Arc<dyn DesktopNotifier>>>>,
}

impl DesktopNotifierSlot {
    pub fn set(&self, notifier: Arc<dyn DesktopNotifier>) {
        match self.inner.lock() {
            Ok(mut slot) => {
                *slot = Some(notifier);
            }
            Err(error) => {
                tracing::warn!("failed to set desktop notification bridge: {error}");
            }
        }
    }
}

impl DesktopNotifier for DesktopNotifierSlot {
    fn show(
        &self,
        title: &str,
        body: Option<&str>,
        image: Option<&str>,
        play_sound: bool,
        attention: bool,
        action: Option<&DesktopNotificationAction>,
    ) -> Result<(), String> {
        let notifier = self
            .inner
            .lock()
            .map_err(|error| format!("desktop notification bridge lock poisoned: {error}"))?
            .clone();
        let Some(notifier) = notifier else {
            return Ok(());
        };
        notifier.show(title, body, image, play_sound, attention, action)
    }
}

pub(super) fn send_desktop_notification(
    notifier: &dyn DesktopNotifier,
    render: &RenderedNotification,
    kind: ActivityKind,
    group_name: &str,
    preferences: &NotificationDeliveryPreferences,
    local_image: Option<&str>,
    action: Option<&DesktopNotificationAction>,
) {
    let title = desktop_notification_title(kind, group_name, &render.title);
    let attention = kind == ActivityKind::GroupQueueReady;
    let play_sound = preferences.desktop_notification_sound
        || (attention && !preferences.queue_ready_sound_follows_notification_sound);
    if let Err(error) = notifier.show(
        &title,
        non_empty(&render.body),
        local_image,
        play_sound,
        attention,
        action,
    ) {
        tracing::warn!("[Desktop] notification send failed: {error}");
    }
}

fn desktop_notification_title<'a>(
    kind: ActivityKind,
    group_name: &str,
    title: &'a str,
) -> Cow<'a, str> {
    let group_name = group_name.trim();
    if kind == ActivityKind::GroupAnnouncement && !group_name.is_empty() {
        return Cow::Owned(format!("{group_name} · {title}"));
    }
    Cow::Borrowed(title)
}

fn non_empty(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use vrcx_0_core::OwnerId;

    use super::{desktop_notification_title, ActivityKind, DesktopNotificationAction};

    #[test]
    fn group_announcement_title_includes_source_group() {
        assert_eq!(
            desktop_notification_title(
                ActivityKind::GroupAnnouncement,
                "Maple Club",
                "Group Announcement"
            ),
            "Maple Club · Group Announcement"
        );
        assert_eq!(
            desktop_notification_title(ActivityKind::GroupAnnouncement, "", "Group Announcement"),
            "Group Announcement"
        );
        assert_eq!(
            desktop_notification_title(
                ActivityKind::GroupInformative,
                "Maple Club",
                "Group Information"
            ),
            "Group Information"
        );
    }

    #[test]
    fn open_user_profile_action_requires_canonical_owner_and_actor_ids() {
        let action = DesktopNotificationAction::open_user_profile(
            &OwnerId::new("usr_12345678-1234-1234-1234-1234567890ab"),
            "usr_abcdefab-cdef-abcd-efab-cdefabcdefab",
        );

        assert_eq!(
            action,
            Some(DesktopNotificationAction {
                owner_user_id: OwnerId::new("usr_12345678-1234-1234-1234-1234567890ab"),
                target: super::DesktopNotificationTarget::OpenUserProfile {
                    user_id: "usr_abcdefab-cdef-abcd-efab-cdefabcdefab".into(),
                },
            })
        );
        assert!(DesktopNotificationAction::open_user_profile(
            &OwnerId::new("usr_invalid"),
            "usr_abcdefab-cdef-abcd-efab-cdefabcdefab"
        )
        .is_none());
    }

    #[test]
    fn a_place_opens_only_when_it_is_a_real_world_location() {
        let owner = OwnerId::new("usr_12345678-1234-1234-1234-1234567890ab");
        let location = "wrld_12345678-1234-1234-1234-1234567890ab:12345~region(jp)";

        assert_eq!(
            DesktopNotificationAction::open_location(&owner, location),
            Some(DesktopNotificationAction {
                owner_user_id: owner.clone(),
                target: super::DesktopNotificationTarget::OpenLocation {
                    location: location.into(),
                },
            })
        );
        assert!(DesktopNotificationAction::open_location(&owner, "private").is_none());
        assert!(DesktopNotificationAction::open_location(&owner, "").is_none());
    }

    #[test]
    fn queue_ready_requests_attention_and_its_sound_can_ignore_the_global_switch() {
        use std::sync::Mutex;

        use vrcx_0_application_activity::notification::RenderedNotification;

        use super::{send_desktop_notification, NotificationDeliveryPreferences};

        #[derive(Default)]
        struct Recorder(Mutex<Vec<(bool, bool)>>);
        impl super::DesktopNotifier for Recorder {
            fn show(
                &self,
                _: &str,
                _: Option<&str>,
                _: Option<&str>,
                play_sound: bool,
                attention: bool,
                _: Option<&DesktopNotificationAction>,
            ) -> Result<(), String> {
                self.0.lock().unwrap().push((play_sound, attention));
                Ok(())
            }
        }

        let send = |kind, sound, follows| {
            let recorder = Recorder::default();
            let render = RenderedNotification {
                title: "Title".into(),
                body: String::new(),
                text: String::new(),
                display_location: String::new(),
                image_url: String::new(),
            };
            let preferences = NotificationDeliveryPreferences {
                desktop_notification_sound: sound,
                queue_ready_sound_follows_notification_sound: follows,
                ..NotificationDeliveryPreferences::default()
            };
            send_desktop_notification(&recorder, &render, kind, "", &preferences, None, None);
            recorder.0.into_inner().unwrap()[0]
        };

        let queue = ActivityKind::GroupQueueReady;
        let other = ActivityKind::GroupAnnouncement;
        // (play_sound, attention)
        assert_eq!(send(queue, false, true), (false, true));
        assert_eq!(send(queue, true, true), (true, true));
        assert_eq!(send(queue, false, false), (true, true));
        assert_eq!(send(other, false, false), (false, false));
        assert_eq!(send(other, true, true), (true, false));
    }
}
