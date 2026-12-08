//! Lightweight intent routing: a matched query narrows the visible tool set and
//! injects a focused constraint, steering a weak model onto one aggregate tool
//! instead of free-planning across the whole toolset. A keyword fast-path runs
//! first; on a miss, a stateless side-channel LLM call matches the intent
//! semantically in any language. Unmatched queries fall through to the normal
//! agent loop.

use vrcx_0_contracts::llm::{ChatMessage, LlmRequestOptions, ToolDefinition};

use crate::ports::AssistantLlmClientPort;

#[derive(Clone, Copy)]
pub(crate) struct Playbook {
    tool_whitelist: &'static [&'static str],
    constraint_prompt: &'static str,
}

impl Playbook {
    pub(crate) fn constraint_prompt(&self) -> &'static str {
        self.constraint_prompt
    }

    pub(crate) fn filter_tools(&self, tools: &[ToolDefinition]) -> Vec<ToolDefinition> {
        tools
            .iter()
            .filter(|tool| self.tool_whitelist.contains(&tool.name.as_str()))
            .cloned()
            .collect()
    }
}

/// Tools kept out of a weak model's fallback toolset when no playbook matched:
/// the raw mutual-friend graph (an answer-shaped tool supersedes it for the
/// common question and weak models drown in its nodes+edges) and the
/// graph-refresh action (infrastructure, not a question to answer). Strong
/// models in open mode are never narrowed and keep these.
const WEAK_FALLBACK_DENYLIST: &[&str] = &["get_social_graph", "refresh_mutual_graph"];

/// Drop the advanced/non-answer tools above from the full toolset. Used only on
/// a classify miss while a playbook mode is active; open mode keeps everything.
pub(crate) fn weak_fallback_tools(tools: &[ToolDefinition]) -> Vec<ToolDefinition> {
    tools
        .iter()
        .filter(|tool| !WEAK_FALLBACK_DENYLIST.contains(&tool.name.as_str()))
        .cloned()
        .collect()
}

struct Intent {
    label: &'static str,
    description: &'static str,
    keywords: &'static [&'static str],
    playbook: Playbook,
}

const FRIEND_CIRCLES: Playbook = Playbook {
    tool_whitelist: &["get_friend_circles"],
    constraint_prompt: "The user is asking which of their friends know each other (friend \
groups / circles). Call get_friend_circles exactly once; it returns ready-made \
mutual-friendship circles with a summary. Narrate from that summary and the circle rows - \
do not attempt graph reasoning yourself. Circles reflect who is friends with whom (mutual \
connections), which is not the same as who plays together.",
};

const CO_PRESENCE: Playbook = Playbook {
    tool_whitelist: &["get_copresence_summary"],
    constraint_prompt: "The user wants to know who they play with or spend the most time with. \
Call get_copresence_summary once; it returns people ranked by time spent together, computed \
from the local game log (reliable even for private instances you attended). It defaults to \
current friends and is already ranked - read the top rows, do not loop or re-rank. For an \
all-time / 'ever' question omit timeWindow entirely; only pass a window if the user named a \
period. This measures time played together, which is not the same as who is friends with whom.",
};

const BEST_TIME: Playbook = Playbook {
    tool_whitelist: &["get_best_time_to_play"],
    constraint_prompt: "The user wants the best time to log on to find the most friends online. \
Call get_best_time_to_play once; it returns hour-of-day or weekday buckets ranked by how many \
distinct friends come online, already in the user's local time. Narrate the peak buckets from \
the summary; do not tally the raw log yourself. This is about the whole friend list, not one \
named person.",
};

const ACTIVITY_PATTERN: Playbook = Playbook {
    tool_whitelist: &["get_friend_activity_pattern"],
    constraint_prompt: "The user wants to know when a specific friend is usually online. Call \
get_friend_activity_pattern once with that friend (a display name is accepted directly). It \
buckets their online/offline log by hour-of-day or weekday, already in the user's local time. \
Narrate the busiest buckets from the summary. This describes one person's pattern, not the \
best time to catch the most people.",
};

const ONLINE_FRIENDS: Playbook = Playbook {
    tool_whitelist: &["get_online_friends"],
    constraint_prompt: "The user wants to know who is online right now or who they can join. \
Call get_online_friends once; it lists friends currently online with their location and \
instance access, from live session memory (realtime, not history). Narrate the summary and \
rows. Private instances may be redacted by VRChat privacy rules - say so if the list looks \
incomplete; never guess hidden locations.",
};

const ACTIVITY_TIMELINE: Playbook = Playbook {
    tool_whitelist: &["get_activity_timeline"],
    constraint_prompt: "The user wants to know how their own playtime is distributed over time \
(which months, weeks, or days they played most, or their trend). Call get_activity_timeline \
once; it buckets the user's own play history by year/month/week/day-of-week/hour-of-day with a \
ready summary, already in the user's local time. Pass timeWindow for the period the user \
named; omit it only when they ask about all history. Narrate the peak buckets from the \
summary; do not add up sessions yourself.",
};

const SOCIAL_RECAP: Playbook = Playbook {
    tool_whitelist: &["summarize_social_period"],
    constraint_prompt: "The user wants an overall recap of their recent social activity (their \
week, month, or a period). Call summarize_social_period once; it composes several analyses - \
your activity, top companions, new and fading friends, top worlds, best times - into one \
bundle to narrate. Read the whole bundle and summarize it; do not separately call the \
individual tools it already includes.",
};

const APP_SETTINGS: Playbook = Playbook {
    tool_whitelist: &[
        "read_docs",
        "show_in_docs",
        "find_settings",
        "show_in_settings",
        "change_setting",
        "read_vrcx_world_data",
        "read_vrcx_custom_tags",
        "import_vrcx_world_data",
        "merge_profile_database",
        "forget_vrcx_world_data",
    ],
    constraint_prompt: "The user is asking about VRCX-0-Nanashi itself: how a page or feature \
works, where a button or setting is, what it does, or to change one. For a page, button or \
feature, call read_docs with a few words and answer from the sections it returns, including \
the exact button label and location. Check the docs before saying a feature is missing; \
if search finds nothing useful, try a shorter query or read the relevant page section. \
A question about where or how to use a button asks for directions, not an action. \
For a setting, call \
find_settings with a few words describing it, then answer from the label, description and \
location it returns (Settings > tab > card). To point the user at \
it, link it with its `link` value as a markdown link target or call show_in_settings. When the user asks to change a supported setting, prefer calling \
change_setting once with a value of the reported kind; it shows an in-chat permission card \
and waits for Allow or Deny. The card is the confirmation, so do not first ask for a yes in \
plain text or just give manual instructions. Use it only for a change the user asked for \
or agreed to. Never invent \
settings, locations or values. To show what worlds saved (Persistent World Info) or the \
custom tags VRCX programs set, use read_vrcx_world_data or read_vrcx_custom_tags. To import \
VRCX's world data or merge another profile's database, call import_vrcx_world_data or \
merge_profile_database once the user asked for it, and forget_vrcx_world_data to delete \
what one world saved; each shows an approval card.",
};

const INTENTS: &[Intent] = &[
    Intent {
        label: "circles",
        description: "which of the user's own friends know each other; friend groups or \
mutual-friendship clusters (who is friends with whom, not who plays together)",
        keywords: &[
            "friend group",
            "friend circle",
            "know each other",
            "knows who",
        ],
        playbook: FRIEND_CIRCLES,
    },
    Intent {
        label: "copresence",
        description: "who the user plays with or spends the most time together with \
(co-presence ranking); not who is friends with whom",
        keywords: &[
            "play with most",
            "play with the most",
            "spend the most time",
            "who do i play with",
        ],
        playbook: CO_PRESENCE,
    },
    Intent {
        label: "best_time",
        description: "the best time of day or week to log on to find the most friends online, \
across the whole friend list",
        keywords: &[
            "best time to play",
            "when can i find",
            "when should i log",
            "when are the most",
        ],
        playbook: BEST_TIME,
    },
    Intent {
        label: "activity_pattern",
        description: "when one specific named friend is usually online (that single person's \
activity pattern)",
        keywords: &["usually online", "usually on at", "what time is"],
        playbook: ACTIVITY_PATTERN,
    },
    Intent {
        label: "online_friends",
        description: "who is online right now / who the user can join at this moment (realtime \
presence)",
        keywords: &[
            "who is online",
            "who's online",
            "online right now",
            "online now",
            "who can i join",
        ],
        playbook: ONLINE_FRIENDS,
    },
    Intent {
        label: "activity_timeline",
        description: "how the user's own playtime is distributed over time - which months, \
weeks, or days they played most, or their personal play trend",
        keywords: &[
            "which month",
            "which week",
            "most active month",
            "play trend",
            "when did i play",
        ],
        playbook: ACTIVITY_TIMELINE,
    },
    Intent {
        label: "social_recap",
        description: "an overall recap or summary of the user's recent social activity over a \
period (their week or month)",
        keywords: &[
            "recap my",
            "summarize my week",
            "summarize my month",
            "how was my week",
            "how was my month",
        ],
        playbook: SOCIAL_RECAP,
    },
    Intent {
        label: "app_settings",
        description: "how to use VRCX-0-Nanashi itself: how a page or feature of the app works, \
where a page, button, setting or option is, what a setting does, or asking to turn a setting on or off or \
change it",
        keywords: &[
            "setting",
            "button",
            "refresh all friend profiles",
            "refresh friend profiles",
            "refresh friends profile",
            "refresh friends list",
            "load friend details",
            "turn on ",
            "turn off ",
            "where do i find",
            "where can i find",
            "how do i change",
            "how do i enable",
            "how do i disable",
            "how does the app",
            "documentation",
            " docs",
            "badge",
            "telemetry",
            "adoption count",
            "census",
        ],
        playbook: APP_SETTINGS,
    },
];

pub(crate) fn classify_keyword(user_text: &str) -> Option<Playbook> {
    let text = user_text.to_lowercase();
    INTENTS
        .iter()
        .find(|intent| intent.keywords.iter().any(|keyword| text.contains(keyword)))
        .map(|intent| intent.playbook)
}

/// One non-streaming LLM call over an independent message list to match the
/// intent semantically in any language. It never enters the main conversation
/// history and emits no events; any error or no-match returns None so the caller
/// falls back to the full toolset.
pub(crate) async fn classify_llm(
    client: &dyn AssistantLlmClientPort,
    user_text: &str,
) -> Option<Playbook> {
    let messages = classify_messages(user_text);
    let options = LlmRequestOptions::default();
    let turn = match client
        .stream_chat(&messages, &[], &options, Box::new(|_| {}))
        .await
    {
        Ok(turn) => turn,
        Err(error) => {
            tracing::error!(%error, "assistant: intent classify call failed");
            return None;
        }
    };
    matched_intent(&turn.content).map(|intent| intent.playbook)
}

fn classify_prompt() -> String {
    let mut prompt = String::from(
        "Classify a question asked to the VRCX-0-Nanashi AI Assistant (VRChat social history \
and help with the app's settings) into one intent. The question may be in any language. Reply with exactly one label from the list below, or `none` if \
none fit. Output only the label, nothing else.\n\nIntents:\n",
    );
    for intent in INTENTS {
        prompt.push_str("- ");
        prompt.push_str(intent.label);
        prompt.push_str(": ");
        prompt.push_str(intent.description);
        prompt.push('\n');
    }
    prompt
}

fn classify_messages(user_text: &str) -> Vec<ChatMessage> {
    vec![
        ChatMessage::system(classify_prompt()),
        ChatMessage::user(user_text.to_string()),
    ]
}

fn matched_intent(output: &str) -> Option<&'static Intent> {
    let lowered = output.to_lowercase();
    let trimmed = lowered.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    INTENTS
        .iter()
        .find(|intent| intent.label == trimmed)
        .or_else(|| {
            INTENTS
                .iter()
                .filter(|intent| lowered.contains(intent.label))
                .min_by_key(|intent| lowered.find(intent.label).unwrap_or(usize::MAX))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> ToolDefinition {
        crate::test_support::tool_def(name, serde_json::Value::Null)
    }

    #[test]
    fn keyword_matches_circle_phrasings() {
        assert!(classify_keyword("which of my friends know each other?").is_some());
        assert!(classify_keyword("show me my friend groups").is_some());
    }

    #[test]
    fn keyword_ignores_other_questions() {
        assert!(classify_keyword("what is the weather like").is_none());
        assert!(classify_keyword("who knows where alice went").is_none());
        assert!(classify_keyword("我的好友圈").is_none());
    }

    #[test]
    fn matched_intent_parses_label_leniently() {
        assert_eq!(
            matched_intent("circles").map(|intent| intent.label),
            Some("circles")
        );
        assert_eq!(
            matched_intent("The intent is circles.").map(|intent| intent.label),
            Some("circles")
        );
        assert!(matched_intent("none").is_none());
        assert!(matched_intent("teleport").is_none());
    }

    #[test]
    fn keywords_do_not_collide_across_intents() {
        for (index, left) in INTENTS.iter().enumerate() {
            for right in &INTENTS[index + 1..] {
                for left_keyword in left.keywords {
                    for right_keyword in right.keywords {
                        assert!(
                            !left_keyword.contains(right_keyword)
                                && !right_keyword.contains(left_keyword),
                            "keyword collision between `{}` and `{}`: `{left_keyword}` vs `{right_keyword}` \
(classify_keyword would silently resolve to whichever intent is listed first)",
                            left.label,
                            right.label,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn weak_fallback_drops_advanced_keeps_leaf_and_analyze() {
        let tools = vec![
            tool("get_social_graph"),
            tool("refresh_mutual_graph"),
            tool("get_friend_circles"),
            tool("find_user"),
            tool("get_copresence_summary"),
        ];
        let names: Vec<String> = weak_fallback_tools(&tools)
            .into_iter()
            .map(|definition| definition.name)
            .collect();
        assert!(!names.contains(&"get_social_graph".to_string()));
        assert!(!names.contains(&"refresh_mutual_graph".to_string()));
        assert!(names.contains(&"get_friend_circles".to_string()));
        assert!(names.contains(&"find_user".to_string()));
        assert!(names.contains(&"get_copresence_summary".to_string()));
    }

    #[test]
    fn keyword_matches_new_intents() {
        assert!(classify_keyword("who do i play with the most").is_some());
        assert!(classify_keyword("best time to play tonight").is_some());
        assert!(classify_keyword("who is online now").is_some());
        assert!(classify_keyword("which month did i play most").is_some());
        assert!(classify_keyword("recap my week").is_some());
        assert!(classify_keyword("where do i find the badge settings").is_some());
    }

    #[test]
    fn settings_questions_keep_only_settings_tools() {
        let tools = vec![
            tool("find_settings"),
            tool("show_in_settings"),
            tool("change_setting"),
            tool("get_copresence_summary"),
        ];
        let filtered = classify_keyword("Turn off the compact tables setting")
            .unwrap()
            .filter_tools(&tools);
        let names: Vec<&str> = filtered.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["find_settings", "show_in_settings", "change_setting"]
        );
        assert!(classify_keyword("what do the docs say about sync").is_some());
        // With edit requests off, change_setting is not visible to filter.
        let read_only = classify_keyword("which setting hides unfriends")
            .unwrap()
            .filter_tools(&tools[..2]);
        assert_eq!(read_only.len(), 2);
        assert!(classify_keyword("who is online now")
            .unwrap()
            .filter_tools(&tools)
            .is_empty());
    }

    #[test]
    fn profile_refresh_button_questions_use_docs_instead_of_graph_actions() {
        let tools = vec![
            tool("read_docs"),
            tool("show_in_docs"),
            tool("refresh_mutual_graph"),
            tool("get_friend_profile"),
        ];
        for question in [
            "Where if the refresh friends profile button?",
            "Where is Refresh all friend profiles?",
            "How do I refresh friend profiles?",
            "Where is Refresh friends list?",
            "Where is Load friend details?",
        ] {
            let filtered = classify_keyword(question)
                .expect("profile refresh help should match app help")
                .filter_tools(&tools);
            let names: Vec<&str> = filtered.iter().map(|tool| tool.name.as_str()).collect();
            assert_eq!(names, ["read_docs", "show_in_docs"], "{question}");
        }
    }

    #[test]
    fn matched_intent_resolves_each_label() {
        for label in [
            "circles",
            "copresence",
            "best_time",
            "activity_pattern",
            "online_friends",
            "activity_timeline",
            "social_recap",
            "app_settings",
        ] {
            assert_eq!(
                matched_intent(label).map(|intent| intent.label),
                Some(label)
            );
        }
    }

    #[test]
    fn classifier_request_uses_one_leading_system_message() {
        let messages = classify_messages("什麼時候是拜訪線上好友的最佳時機？");

        let roles: Vec<&str> = messages
            .iter()
            .map(|message| message.role.as_str())
            .collect();
        assert_eq!(roles, vec!["system", "user"]);
    }

    #[test]
    fn whitelist_keeps_only_circles() {
        let tools = vec![tool("get_friend_circles"), tool("get_social_graph")];
        let filtered = classify_keyword("which of my friends know each other")
            .unwrap()
            .filter_tools(&tools);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "get_friend_circles");
    }
}
