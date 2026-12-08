//! AeroCloud v8 client that targets either personal or organisation endpoints.
//!
//! Every method calls the personal endpoint (e.g. `/v8/projects`) in the personal
//! workspace, or its organisation counterpart (e.g. `/org/{org_id}/v8/projects`) otherwise.
//! Both are generated from the schema, so any divergence between the two breaks the build.

use super::{
    ApiError, Client, Error, ResponseValue, Workspace,
    types::{
        CreateFileV8Params, CreateProjectV8Params, CreateSimulationV8Params,
        FileStatusV8, FileV8, FluidSpeed, Id, IdempotencyKey, ListPageFilesV8,
        ListPageProjectsV8, ListPageSimulationsV8, OrgSimulationsV8ListMetadata,
        PaginationLimit, PaginationOffset, ProjectStatus, ProjectV8,
        SimulationQualityV8, SimulationStatusV8, SimulationV8,
        SimulationsV8ListMetadata,
    },
};

type Res<T> = Result<ResponseValue<T>, ApiError>;

#[derive(Debug, Clone)]
pub struct V8Client {
    inner: Client,
    workspace: Workspace,
}

/// Generates methods that forward their arguments as-is to either endpoint.
macro_rules! dispatch {
    ($(
        fn $name:ident / $org_name:ident ( $($arg:ident : $ty:ty),* $(,)? ) -> $ret:ty;
    )*) => {
        $(
            pub async fn $name(&self, $($arg: $ty),*) -> Res<$ret> {
                match &self.workspace {
                    Workspace::Personal => self.inner.$name($($arg),*).await,
                    Workspace::Org(org_id) => {
                        self.inner.$org_name(org_id, $($arg),*).await
                    }
                }
                .map_err(ApiError::from)
            }
        )*
    };
}

/// Filters for [`V8Client::simulations_v8_list`].
#[derive(Debug, Clone, Default)]
pub struct SimulationsFilter {
    pub status: Option<SimulationStatusV8>,
    pub quality: Option<SimulationQualityV8>,
    pub fluid_speed: Option<FluidSpeed>,
    pub yaw: Option<f64>,
    pub pitch: Option<f64>,
    pub metadata: Option<SimulationsV8ListMetadata>,
}

impl V8Client {
    pub const fn new(inner: Client, workspace: Workspace) -> Self {
        Self { inner, workspace }
    }

    pub const fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    dispatch! {
        fn projects_v8_list / org_projects_v8_list(
            limit: Option<&PaginationLimit>,
            offset: Option<&PaginationOffset>,
            status: Option<ProjectStatus>,
        ) -> ListPageProjectsV8;

        fn projects_v8_get / org_projects_v8_get(id: &Id) -> ProjectV8;

        fn projects_v8_create / org_projects_v8_create(
            idempotency_key: &IdempotencyKey,
            body: &CreateProjectV8Params,
        ) -> ProjectV8;

        fn projects_v8_delete / org_projects_v8_delete(id: &Id) -> ();

        fn simulations_v8_get / org_simulations_v8_get(id: &Id) -> SimulationV8;

        fn simulations_v8_delete / org_simulations_v8_delete(id: &Id) -> ();

        fn simulations_v8_submit / org_simulations_v8_submit(
            id: &Id,
            idempotency_key: &IdempotencyKey,
        ) -> SimulationV8;

        fn simulations_v8_create / org_simulations_v8_create(
            idempotency_key: &IdempotencyKey,
            body: &CreateSimulationV8Params,
        ) -> SimulationV8;

        fn simulations_v8_create_draft / org_simulations_v8_create_draft(
            idempotency_key: &IdempotencyKey,
            body: &CreateSimulationV8Params,
        ) -> SimulationV8;

        fn files_v8_list / org_files_v8_list(
            limit: Option<&PaginationLimit>,
            offset: Option<&PaginationOffset>,
            status: Option<FileStatusV8>,
            unused: Option<bool>,
        ) -> ListPageFilesV8;

        fn files_v8_get / org_files_v8_get(id: &Id) -> FileV8;

        fn files_v8_delete / org_files_v8_delete(id: &Id) -> ();

        fn files_v8_create / org_files_v8_create(
            idempotency_key: &IdempotencyKey,
            body: &CreateFileV8Params,
        ) -> FileV8;

        fn files_v8_finalise / org_files_v8_finalise(
            id: &Id,
            idempotency_key: &IdempotencyKey,
        ) -> FileV8;
    }

    pub async fn simulations_v8_list(
        &self,
        project_id: &Id,
        limit: Option<&PaginationLimit>,
        offset: Option<&PaginationOffset>,
        filter: &SimulationsFilter,
    ) -> Res<ListPageSimulationsV8> {
        let SimulationsFilter {
            status,
            quality,
            fluid_speed,
            yaw,
            pitch,
            metadata,
        } = filter;

        match &self.workspace {
            Workspace::Personal => {
                self.inner
                    .simulations_v8_list(
                        project_id,
                        fluid_speed.as_ref(),
                        limit,
                        metadata.as_ref(),
                        offset,
                        *pitch,
                        *quality,
                        *status,
                        *yaw,
                    )
                    .await
            }
            Workspace::Org(org_id) => {
                let metadata = metadata
                    .as_deref()
                    .map(|v| OrgSimulationsV8ListMetadata::try_from(v.as_str()))
                    .transpose()
                    .map_err(|err| Error::InvalidRequest(err.to_string()))?;

                self.inner
                    .org_simulations_v8_list(
                        org_id,
                        project_id,
                        fluid_speed.as_ref(),
                        limit,
                        metadata.as_ref(),
                        offset,
                        *pitch,
                        *quality,
                        *status,
                        *yaw,
                    )
                    .await
            }
        }
        .map_err(ApiError::from)
    }
}
