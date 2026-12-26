//! 原生首页的本地状态。资源和活动均为本次预览的合成数据。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    Develop,
    Data,
    Connect,
    Observe,
    Activity,
    Settings,
}

impl Page {
    pub(super) const ALL: [Self; 7] = [
        Self::Home,
        Self::Develop,
        Self::Data,
        Self::Connect,
        Self::Observe,
        Self::Activity,
        Self::Settings,
    ];

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Develop => "Develop",
            Self::Data => "Data",
            Self::Connect => "Connect",
            Self::Observe => "Observe",
            Self::Activity => "Activity",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Resource {
    Repo,
    Database,
    Connection,
    Host,
}

impl Resource {
    pub(super) const ALL: [Self; 4] = [Self::Repo, Self::Database, Self::Connection, Self::Host];

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Repo => "atlas-service",
            Self::Database => "Atlas test · PostgreSQL",
            Self::Connection => "Atlas connection fixture",
            Self::Host => "Local demo host",
        }
    }

    pub(super) const fn kind(self) -> &'static str {
        match self {
            Self::Repo => "Git & files",
            Self::Database => "SQL sample",
            Self::Connection => "Connection preview",
            Self::Host => "Diagnostics",
        }
    }

    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::Repo => "Read-only changes · main branch",
            Self::Database => "Fixed 100-row dataset · no database",
            Self::Connection => "Inspect, prepare and close a synthetic session",
            Self::Host => "Synthetic metrics and process samples",
        }
    }

    pub(super) const fn route(self) -> Page {
        match self {
            Self::Repo => Page::Develop,
            Self::Database => Page::Data,
            Self::Connection => Page::Connect,
            Self::Host => Page::Observe,
        }
    }

    fn matches(self, query: &str) -> bool {
        [
            self.title(),
            self.kind(),
            self.description(),
            self.route().title(),
        ]
        .join(" ")
        .to_lowercase()
        .contains(query)
    }
}

pub(super) struct HomeState {
    pub(super) selected: Option<Resource>,
    pub(super) query: String,
    pub(super) page: Page,
    pub(super) dark: bool,
    pub(super) compact: bool,
    pub(super) focus: bool,
    pub(super) details: bool,
    pub(super) recent_open: bool,
    pub(super) status: Option<String>,
    pub(super) activity: Vec<String>,
}

impl Default for HomeState {
    fn default() -> Self {
        Self {
            selected: Some(Resource::Repo),
            query: String::new(),
            page: Page::Home,
            dark: false,
            compact: false,
            focus: false,
            details: false,
            recent_open: false,
            status: None,
            activity: Vec::new(),
        }
    }
}

impl HomeState {
    pub(super) fn matching(&self) -> Vec<Resource> {
        let query = self.query.trim().to_lowercase();
        Resource::ALL
            .into_iter()
            .filter(|resource| resource.matches(&query))
            .collect()
    }

    /// 筛选期间优先保留仍可见的选择，否则显示第一项。
    pub(super) fn effective(&self) -> Option<Resource> {
        self.resolved().1
    }

    pub(super) fn resolved(&self) -> (Vec<Resource>, Option<Resource>) {
        let matches = self.matching();
        let selected = self
            .selected
            .filter(|resource| matches.contains(resource))
            .or_else(|| matches.first().copied());
        (matches, selected)
    }

    pub(super) fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
        self.status = None;
    }

    pub(super) fn select(&mut self, resource: Resource) {
        if self.matching().contains(&resource) {
            let message = format!("Selected {}", resource.title());
            if self.selected != Some(resource) {
                self.selected = Some(resource);
                self.record(message.clone());
            }
            self.status = Some(message);
        }
    }

    pub(super) fn open_selected(&self) -> Option<Page> {
        self.effective().map(Resource::route)
    }

    pub(super) fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.status = None;
        if self.page == Page::Home {
            self.query.clear();
        }
        let resource = Resource::ALL
            .into_iter()
            .find(|resource| resource.route() == page);
        if let Some(resource) = resource {
            self.selected = Some(resource);
            // 查看活动和偏好不会把最近一次资源操作挤出列表。
            self.record(format!("Opened {} in {}", resource.title(), page.title()));
        }
        self.page = page;
        self.details = false;
    }

    pub(super) fn refresh(&mut self) {
        let message = format!("Refreshed {} preview", self.page.title());
        self.status = Some(message.clone());
        self.record(message);
    }

    /// 活动记录仅保存在当前窗口，限制数量避免长期增长。
    pub(super) fn record(&mut self, message: String) {
        self.activity.insert(0, message);
        self.activity.truncate(50);
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;
