use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CmCondition {
    #[serde(rename = "type", default)]
    pub type_: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct IssuerRef {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CmSpec {
    #[serde(default)]
    pub secret_name: String,
    #[serde(default)]
    pub issuer_ref: IssuerRef,
    #[serde(default)]
    pub dns_names: Vec<String>,
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub dns_name: String,
    #[serde(default)]
    pub self_signed: Option<Value>,
    #[serde(default)]
    pub ca: Option<Value>,
    #[serde(default)]
    pub acme: Option<Value>,
    #[serde(default)]
    pub vault: Option<Value>,
    #[serde(default)]
    pub venafi: Option<Value>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CmStatus {
    #[serde(default)]
    pub conditions: Vec<CmCondition>,
    #[serde(default)]
    pub not_after: String,
    #[serde(default)]
    pub state: String,
}

macro_rules! cm_resource {
    ($name:ident, $kind:literal, $plural:literal, $scope:ty) => {
        #[derive(Deserialize, Clone, Debug, Default)]
        pub struct $name {
            #[serde(default)]
            pub metadata: ObjectMeta,
            #[serde(default)]
            pub spec: CmSpec,
            #[serde(default)]
            pub status: CmStatus,
        }

        impl k8s_openapi::Resource for $name {
            const API_VERSION: &'static str = "cert-manager.io/v1";
            const GROUP: &'static str = "cert-manager.io";
            const KIND: &'static str = $kind;
            const VERSION: &'static str = "v1";
            const URL_PATH_SEGMENT: &'static str = $plural;
            type Scope = $scope;
        }

        impl k8s_openapi::ListableResource for $name {
            const LIST_KIND: &'static str = concat!($kind, "List");
        }

        impl k8s_openapi::Metadata for $name {
            type Ty = ObjectMeta;

            fn metadata(&self) -> &ObjectMeta {
                &self.metadata
            }

            fn metadata_mut(&mut self) -> &mut ObjectMeta {
                &mut self.metadata
            }
        }
    };
}

cm_resource!(
    CmCertificate,
    "Certificate",
    "certificates",
    k8s_openapi::NamespaceResourceScope
);
cm_resource!(
    CmCertificateRequest,
    "CertificateRequest",
    "certificaterequests",
    k8s_openapi::NamespaceResourceScope
);
cm_resource!(
    CmIssuer,
    "Issuer",
    "issuers",
    k8s_openapi::NamespaceResourceScope
);
cm_resource!(
    CmClusterIssuer,
    "ClusterIssuer",
    "clusterissuers",
    k8s_openapi::ClusterResourceScope
);
cm_resource!(
    CmOrder,
    "Order",
    "orders",
    k8s_openapi::NamespaceResourceScope
);
cm_resource!(
    CmChallenge,
    "Challenge",
    "challenges",
    k8s_openapi::NamespaceResourceScope
);
