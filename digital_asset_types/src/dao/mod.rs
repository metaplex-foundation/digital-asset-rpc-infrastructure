#![allow(ambiguous_glob_reexports)]
mod full_asset;
mod generated;
pub mod scopes;
use crate::rpc::{filter::TokenTypeClass, Interface};

use self::sea_orm_active_enums::{
    OwnerType, RoyaltyTargetType, SpecificationAssetClass, SpecificationVersions,
};
pub use full_asset::*;
pub use generated::*;
pub mod extensions;

pub const SELLER_FEE_BASIS_POINTS_INHERIT: i32 = 65_535;

use sea_orm::{
    entity::*,
    sea_query::Expr,
    sea_query::{ConditionType, IntoCondition, SimpleExpr},
    Condition, DbErr, RelationDef,
};
use serde::{Deserialize, Serialize};

pub struct GroupingSize {
    pub size: u64,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct PageOptions {
    pub limit: u64,
    pub page: Option<u64>,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
    pub cursor: Option<Cursor>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
pub struct Cursor {
    pub id: Option<Vec<u8>>,
}

pub enum Pagination {
    Keyset {
        before: Option<Vec<u8>>,
        after: Option<Vec<u8>>,
    },
    Page {
        page: u64,
    },
    Cursor(Cursor),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchAssetsQuery {
    // Conditions
    pub negate: Option<bool>,
    /// Defaults to [ConditionType::All]
    pub condition_type: Option<ConditionType>,
    pub interface: Option<Interface>,
    pub specification_version: Option<SpecificationVersions>,
    pub specification_asset_class: Option<SpecificationAssetClass>,
    pub owner_address: Option<Vec<u8>>,
    pub owner_type: Option<OwnerType>,
    pub creator_address: Option<Vec<u8>>,
    pub creator_verified: Option<bool>,
    pub authority_address: Option<Vec<u8>>,
    pub grouping: Option<(String, String)>,
    pub delegate: Option<Vec<u8>>,
    pub frozen: Option<bool>,
    pub supply: Option<u64>,
    pub supply_mint: Option<Vec<u8>>,
    pub compressed: Option<bool>,
    pub compressible: Option<bool>,
    pub royalty_target_type: Option<RoyaltyTargetType>,
    pub royalty_target: Option<Vec<u8>>,
    pub royalty_amount: Option<u32>,
    pub burnt: Option<bool>,
    pub json_uri: Option<String>,
    pub name: Option<Vec<u8>>,
    pub token_type: Option<TokenTypeClass>,
    pub is_agent: Option<bool>,
    pub agent_token: Option<Vec<u8>>,
    pub asset_signer: Option<Vec<u8>>,
}

impl SearchAssetsQuery {
    fn validate(&self) -> Result<(), DbErr> {
        if self.token_type.is_some() {
            if self.owner_type.is_some() {
                return Err(DbErr::Custom(
                    "`ownerType` is not supported when using `tokenType` field".to_string(),
                ));
            }
            if self.owner_address.is_none() {
                return Err(DbErr::Custom(
                    "Must provide `ownerAddress` when using `tokenType` field".to_string(),
                ));
            }
            if self.interface.is_some() {
                return Err(DbErr::Custom(
                    "`interface` is not supported when using `tokenType` field".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn conditions(&self) -> Result<(Condition, Vec<RelationDef>), DbErr> {
        self.validate()?;

        let mut conditions = match self.condition_type {
            // None --> default to all when no option is provided
            None | Some(ConditionType::All) => Condition::all(),
            Some(ConditionType::Any) => Condition::any(),
        };

        // Joins
        let mut joins = Vec::new();
        conditions = conditions
            .add_option(
                self.specification_version
                    .clone()
                    .map(|x| asset::Column::SpecificationVersion.eq(x)),
            )
            .add_option(self.token_type.as_ref().map(|x| {
                match x {
                    TokenTypeClass::Compressed => asset::Column::TreeId.is_not_null(),
                    TokenTypeClass::Nft | TokenTypeClass::NonFungible => {
                        asset::Column::TreeId.is_null().and(
                            asset::Column::SpecificationAssetClass
                                .eq(SpecificationAssetClass::Nft)
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::MplCoreAsset))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::ProgrammableNft))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::MplCoreCollection))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::MplCoreGroup))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::NonTransferableNft))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::IdentityNft))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::Print))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::PrintableNft))
                                .or(asset::Column::SpecificationAssetClass
                                    .eq(SpecificationAssetClass::TransferRestrictedNft)),
                        )
                    }
                    TokenTypeClass::Fungible => asset::Column::SpecificationAssetClass
                        .eq(SpecificationAssetClass::FungibleAsset)
                        .or(asset::Column::SpecificationAssetClass
                            .eq(SpecificationAssetClass::FungibleToken)),
                    TokenTypeClass::All => asset::Column::SpecificationAssetClass.is_not_null(),
                }
            }))
            .add_option(
                self.specification_asset_class
                    .clone()
                    .map(|x| asset::Column::SpecificationAssetClass.eq(x)),
            )
            .add_option(self.owner_address.as_ref().map(|o| match self.token_type {
                Some(TokenTypeClass::Fungible) | Some(TokenTypeClass::All) => {
                    let rel = extensions::token_accounts::Relation::Asset
                        .def()
                        .rev()
                        .on_condition(|left, right| {
                            Expr::tbl(right, token_accounts::Column::Mint)
                                .eq(Expr::tbl(left, asset::Column::Id))
                                .into_condition()
                        });
                    joins.push(rel);

                    asset::Column::Owner
                        .eq(o.clone())
                        .or(token_accounts::Column::Owner.eq(o.clone()))
                }
                _ => asset::Column::Owner.eq(o.clone()),
            }))
            .add_option(
                self.delegate
                    .to_owned()
                    .map(|x| asset::Column::Delegate.eq(x)),
            )
            .add_option(self.frozen.map(|x| asset::Column::Frozen.eq(x)))
            .add_option(
                self.supply_mint
                    .to_owned()
                    .map(|x| asset::Column::SupplyMint.eq(x)),
            )
            .add_option(self.compressed.map(|x| asset::Column::Compressed.eq(x)))
            .add_option(self.compressible.map(|x| asset::Column::Compressible.eq(x)))
            .add_option(
                self.royalty_target_type
                    .clone()
                    .map(|x| asset::Column::RoyaltyTargetType.eq(x)),
            )
            .add_option(
                self.royalty_target
                    .to_owned()
                    .map(|x| asset::Column::RoyaltyTarget.eq(x)),
            )
            .add_option(
                self.royalty_amount
                    .map(|x| asset::Column::RoyaltyAmount.eq(x)),
            )
            .add_option(self.burnt.map(|x| asset::Column::Burnt.eq(x)))
            .add_option(self.is_agent.map(|x| asset::Column::IsAgent.eq(x)))
            .add_option(
                self.agent_token
                    .to_owned()
                    .map(|x| asset::Column::AgentToken.eq(x)),
            )
            .add_option(
                self.asset_signer
                    .to_owned()
                    .map(|x| asset::Column::AssetSigner.eq(x)),
            );

        if let Some(s) = self.supply {
            conditions = conditions.add(asset::Column::Supply.eq(s));
        } else {
            // By default, we ignore malformed tokens by ignoring tokens with supply=0
            // unless they are burnt.
            //
            // cNFTs keep supply=1 after they are burnt.
            // Regular NFTs go to supply=0 after they are burnt.
            conditions = conditions.add(
                asset::Column::Supply
                    .ne(0)
                    .or(asset::Column::Burnt.eq(true)),
            )
        }

        if let Some(o) = self.owner_type.clone() {
            conditions = conditions.add(asset::Column::OwnerType.eq(o));
        } else {
            match self.token_type {
                Some(TokenTypeClass::Fungible) => {
                    conditions = conditions.add_option(Some(
                        asset::Column::OwnerType.eq(OwnerType::Token).and(
                            (asset::Column::SpecificationAssetClass
                                .eq(SpecificationAssetClass::FungibleToken))
                            .or(asset::Column::SpecificationAssetClass
                                .eq(SpecificationAssetClass::FungibleAsset)),
                        ),
                    ));
                }
                Some(TokenTypeClass::All) => {
                    conditions = conditions
                        .add_option(Some(asset::Column::SpecificationAssetClass.is_not_null()));
                }
                _ => {
                    // Default to NFTs
                    //
                    // In theory, the owner_type=single check should be sufficient,
                    // however there is an old bug that has marked some non-NFTs as "single" with supply > 1.
                    // The supply check guarentees we do not include those.
                    conditions = conditions.add_option(Some(
                        asset::Column::OwnerType
                            .eq(OwnerType::Single)
                            .and(asset::Column::Supply.lte(1)),
                    ));
                }
            }
        }

        if let Some(c) = self.creator_address.to_owned() {
            conditions = conditions.add(asset_creators::Column::Creator.eq(c));
        }

        // Without specifying the creators themselves, there is no index being hit.
        // So in some rare scenarios, this query could be very slow.
        if let Some(cv) = self.creator_verified.to_owned() {
            conditions = conditions.add(asset_creators::Column::Verified.eq(cv));
        }

        // If creator_address or creator_verified is set, join with asset_creators
        if self.creator_address.is_some() || self.creator_verified.is_some() {
            let rel = extensions::asset_creators::Relation::Asset
                .def()
                .rev()
                .on_condition(|left, right| {
                    Expr::tbl(right, asset_creators::Column::AssetId)
                        .eq(Expr::tbl(left, asset::Column::Id))
                        .into_condition()
                });
            joins.push(rel);
        }

        if let Some(a) = self.authority_address.to_owned() {
            conditions = conditions.add(asset_authority::Column::Authority.eq(a));
            let rel = extensions::asset_authority::Relation::Asset
                .def()
                .rev()
                .on_condition(|left, right| {
                    Expr::tbl(right, asset_authority::Column::AssetId)
                        .eq(Expr::tbl(left, asset::Column::Id))
                        .into_condition()
                });
            joins.push(rel);
        }

        if let Some(g) = self.grouping.to_owned() {
            let cond = Condition::all()
                .add(asset_grouping::Column::GroupKey.eq(g.0))
                .add(asset_grouping::Column::GroupValue.eq(g.1));
            conditions = conditions.add(cond);
            let rel = extensions::asset_grouping::Relation::Asset
                .def()
                .rev()
                .on_condition(|left, right| {
                    Expr::tbl(right, asset_grouping::Column::AssetId)
                        .eq(Expr::tbl(left, asset::Column::Id))
                        .into_condition()
                });
            joins.push(rel);
        }

        if let Some(ju) = self.json_uri.to_owned() {
            let cond = Condition::all().add(asset_data::Column::MetadataUrl.eq(ju));
            conditions = conditions.add(cond);
            let rel = extensions::asset_data::Relation::Asset
                .def()
                .rev()
                .on_condition(|left, right| {
                    Expr::tbl(right, asset_data::Column::Id)
                        .eq(Expr::tbl(left, asset::Column::AssetData))
                        .into_condition()
                });
            joins.push(rel);
        }

        if let Some(n) = self.name.to_owned() {
            let name_as_str = std::str::from_utf8(&n).map_err(|_| {
                DbErr::Custom(
                    "Could not convert raw name bytes into string for comparison".to_owned(),
                )
            })?;

            conditions = conditions.add(name_contains_expr(name_as_str));
            let rel = extensions::asset_data::Relation::Asset
                .def()
                .rev()
                .on_condition(|left, right| {
                    Expr::tbl(right, asset_data::Column::Id)
                        .eq(Expr::tbl(left, asset::Column::AssetData))
                        .into_condition()
                });
            joins.push(rel);
        }

        Ok((
            match self.negate {
                None | Some(false) => conditions,
                Some(true) => conditions.not(),
            },
            joins,
        ))
    }
}

/// Matches assets whose on-chain name contains `name`, bound as a query parameter.
pub fn name_contains_expr(name: &str) -> SimpleExpr {
    Expr::expr(Expr::cust("chain_data->>'name'")).like(format!("%{}%", name))
}
