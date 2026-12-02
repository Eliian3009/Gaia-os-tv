//! GAIA-TV OS — Module Calendrier Google (julien.dlh@gmail.com) & Météo Québec 3 Jours
//! Zéro allocation dynamique par frame, buffers statiques sécurisés.

#[derive(Clone, Copy, Debug)]
pub struct CalendarEvent {
    pub date_str: &'static str,
    pub time_str: &'static str,
    pub title: &'static str,
    pub location: &'static str,
}

pub const CALENDAR_EVENTS: [CalendarEvent; 4] = [
    CalendarEvent {
        date_str: "Dim 22 Nov",
        time_str: "20:00",
        title: "Nettoyage offre emploi",
        location: "Automatisme Gmail",
    },
    CalendarEvent {
        date_str: "Mar 24 Nov",
        time_str: "15:00",
        title: "Rencontre avec Chloé",
        location: "12227 Rue de L'Hôpital, Québec",
    },
    CalendarEvent {
        date_str: "Mer 09 Déc",
        time_str: "08:45",
        title: "Aide alimentaire",
        location: "Québec Centre",
    },
    CalendarEvent {
        date_str: "Lun 14 Déc",
        time_str: "14:40",
        title: "Psychiatre",
        location: "Clinique Médicale Québec",
    },
];

#[derive(Clone, Copy, Debug)]
pub struct WeatherForecastDay {
    pub day_label: &'static str,
    pub temp_high: i32,
    pub temp_low: i32,
    pub condition: &'static str,
    pub icon_kind: u8, // 0: Dégagé/Soleil, 1: Nuageux, 2: Pluie, 3: Neige
}

pub const QUEBEC_WEATHER_3DAYS: [WeatherForecastDay; 3] = [
    WeatherForecastDay {
        day_label: "Aujourd'hui",
        temp_high: 11,
        temp_low: 2,
        condition: "Ciel Dégagé",
        icon_kind: 0,
    },
    WeatherForecastDay {
        day_label: "Demain",
        temp_high: 9,
        temp_low: 1,
        condition: "Nuageux",
        icon_kind: 1,
    },
    WeatherForecastDay {
        day_label: "Après-demain",
        temp_high: 10,
        temp_low: 1,
        condition: "Nuageux",
        icon_kind: 1,
    },
];

/// Données dynamiques du calendrier et de la météo pour affichage dans le Hub Central
pub struct CalendarWeatherState {
    pub current_temp: i32,
    pub current_condition: &'static str,
    pub account_email: &'static str,
    pub selected_event_idx: usize,
    pub events_count: usize,
}

impl Default for CalendarWeatherState {
    fn default() -> Self {
        Self {
            current_temp: 6,
            current_condition: "Ciel Dégagé",
            account_email: "utilisateur@exemple.com",
            selected_event_idx: 0,
            events_count: CALENDAR_EVENTS.len(),
        }
    }
}

impl CalendarWeatherState {
    pub fn select_next(&mut self) {
        if self.events_count > 0 {
            self.selected_event_idx = (self.selected_event_idx + 1) % self.events_count;
        }
    }

    pub fn select_prev(&mut self) {
        if self.events_count > 0 {
            self.selected_event_idx = (self.selected_event_idx + self.events_count - 1) % self.events_count;
        }
    }

    pub fn current_event(&self) -> CalendarEvent {
        CALENDAR_EVENTS[self.selected_event_idx % CALENDAR_EVENTS.len()]
    }
}
