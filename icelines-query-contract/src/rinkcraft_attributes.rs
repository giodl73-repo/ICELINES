//! Shared vocabulary for descriptive Rinkcraft attributes.

use crate::stats_catalog::StatId;

pub struct AttributeDefinition {
    pub key: &'static str,
    pub label: &'static str,
    pub layer: &'static str,
    pub stat: StatId,
    pub per_game: bool,
    pub unit: &'static str,
    pub meaning: &'static str,
}
pub fn definitions(goalie: bool) -> Vec<AttributeDefinition> {
    use StatId::*;
    if goalie {
        return vec![
        AttributeDefinition{key:"save-outcome",label:"Observed save outcome",layer:"Observed outcome",stat:SavePct,per_game:false,unit:"Pct",meaning:"Saves relative to shots faced; not adjusted for shot quality or a goalie skill estimate."},
        AttributeDefinition{key:"shots-faced",label:"Shots faced",layer:"Workload",stat:ShotsAgainst,per_game:true,unit:"PerGame",meaning:"Shots faced per appearance, including relief appearances; workload, not save effectiveness."},
        AttributeDefinition{key:"starting-workload",label:"Starting workload",layer:"Deployment",stat:GoalieStarts,per_game:false,unit:"Count",meaning:"Starts in this loaded season; affected by season progress and team deployment, not goalie talent."},
    ];
    }
    vec![
        AttributeDefinition{key:"shooting-involvement",label:"Shooting involvement",layer:"Involvement",stat:Shots,per_game:true,unit:"PerGame",meaning:"Shots on goal per appearance, excluding misses and blocked attempts; not finishing ability."},
        AttributeDefinition{key:"assist-output",label:"Assist output",layer:"Observed output",stat:Assists,per_game:true,unit:"PerGame",meaning:"Primary and secondary assists per appearance; production, not passing creativity or chance creation."},
        AttributeDefinition{key:"goal-output",label:"Goal output",layer:"Observed output",stat:Goals,per_game:true,unit:"PerGame",meaning:"Goals per appearance; scoring output, not a persistent finishing estimate."},
        AttributeDefinition{key:"recorded-contact",label:"Recorded contact",layer:"Involvement",stat:Hits,per_game:true,unit:"PerGame",meaning:"Recorded hits per appearance; not pressure, successful recovery or a hunter classification."},
        AttributeDefinition{key:"shot-blocking",label:"Shot-blocking involvement",layer:"Involvement",stat:BlockedShots,per_game:true,unit:"PerGame",meaning:"Recorded blocks per appearance; defending exposure can affect this, not complete defensive effectiveness."},
        AttributeDefinition{key:"ice-time",label:"Ice-time deployment",layer:"Deployment",stat:TotalToiPerGame,per_game:false,unit:"Seconds",meaning:"Average time on ice per appearance; usage, not ability. All manpower situations combined."},
        AttributeDefinition{key:"conversion-outcome",label:"Observed shot conversion",layer:"Observed outcome",stat:ShootingPct,per_game:false,unit:"Pct",meaning:"Goals divided by shots on goal; shot mix and sampling affect it, not a calibrated finisher grade."},
    ]
}
pub fn is_attribute_key(key: &str) -> bool {
    definitions(false)
        .iter()
        .chain(definitions(true).iter())
        .any(|d| d.key == key)
}
