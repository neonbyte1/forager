//! The people of the islands: what they say (by the number of the line's key), want
//! and give, as `NPCQuestAddState` lays it out in Forager 4.1.9.

use super::{Npc, Outcome, Quest, Reward, State};

/// Every person who has something to say.
pub(super) const NPCS: &[Npc] = &[
    Npc {
        object: "objGoblin",
        lines: "dialogueGoblin",
        start: ("bone", "Give"),
        quests: &[
            Quest {
                name: "bone",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[3, 4, 5],
                        next: None,
                        requirement: Some((9, 100)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 16.0),
                                    item: Some(173),
                                    free: false,
                                },
                                Reward::Feat(61),
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[6, 7, 8],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objPrincess",
        lines: "dialoguePrincess",
        start: ("flower", "Give"),
        quests: &[
            Quest {
                name: "flower",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2, 3, 4],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[5, 6],
                        next: None,
                        requirement: Some((6, 40)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[Reward::Drop(90, 2), Reward::Feat(59), Reward::Completed],
                            then: Some(("royal", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "royal",
                states: &[
                    State {
                        name: "Give",
                        lines: &[7, 8, 9],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[10, 11],
                        next: None,
                        requirement: Some((40, 2)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 16.0),
                                    item: Some(171),
                                    free: false,
                                },
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[12, 13, 14, 15, 16],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objOldMan",
        lines: "dialogueOldMan",
        start: ("poop", "Give"),
        quests: &[
            Quest {
                name: "poop",
                states: &[State {
                    name: "Give",
                    lines: &[0, 1],
                    next: None,
                    requirement: None,
                    random: false,
                    outcome: Some(Outcome {
                        rewards: &[Reward::Drop(8, 1)],
                        then: Some(("egg", "Give")),
                    }),
                }],
            },
            Quest {
                name: "egg",
                states: &[
                    State {
                        name: "Give",
                        lines: &[2, 3, 4, 5],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[6, 7, 8, 9, 10],
                        next: None,
                        requirement: Some((52, 1)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 16.0),
                                    item: None,
                                    free: false,
                                },
                                Reward::Feat(65),
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[11, 12, 13],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objGrumpy",
        lines: "dialogueGrumpy",
        start: ("funny", "talk"),
        quests: &[Quest {
            name: "funny",
            states: &[State {
                name: "talk",
                lines: &[0, 1, 2, 3, 4, 5],
                next: Some("talk"),
                requirement: None,
                random: true,
                outcome: None,
            }],
        }],
    },
    Npc {
        object: "objMiner",
        lines: "dialogueMiner",
        start: ("funny1", "talk"),
        quests: &[
            Quest {
                name: "funny1",
                states: &[State {
                    name: "talk",
                    lines: &[0, 1, 2, 3, 4],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
            Quest {
                name: "funny2",
                states: &[State {
                    name: "talk",
                    lines: &[5, 6, 7, 8, 9],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objWizrobChallenge",
        lines: "dialogueWizrob",
        start: ("challenge", "Give"),
        quests: &[Quest {
            name: "challenge",
            states: &[
                State {
                    name: "Give",
                    lines: &[0, 1, 2, 3],
                    next: Some("started"),
                    requirement: None,
                    random: false,
                    outcome: None,
                },
                State {
                    name: "started",
                    lines: &[4, 5],
                    next: None,
                    requirement: Some((9, 10)),
                    random: false,
                    outcome: Some(Outcome {
                        rewards: &[Reward::Challenge],
                        then: None,
                    }),
                },
            ],
        }],
    },
    Npc {
        object: "objArchaeologist",
        lines: "dialogueArchaeologist",
        start: ("gear", "notComplete"),
        quests: &[
            Quest {
                name: "gear",
                states: &[
                    State {
                        name: "notComplete",
                        lines: &[0, 1, 2, 3, 4],
                        next: Some("notComplete"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "complete",
                        lines: &[5, 6, 7],
                        next: None,
                        requirement: None,
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[Reward::Chest {
                                at: (8.0, 24.0),
                                item: Some(168),
                                free: true,
                            }],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[8, 9, 10],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objEngineer",
        lines: "dialogueEngineer",
        start: ("factory", "Give"),
        quests: &[
            Quest {
                name: "factory",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[3, 4, 5],
                        next: None,
                        requirement: Some((39, 10)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 32.0),
                                    item: None,
                                    free: false,
                                },
                                Reward::Feat(63),
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[6, 7, 8],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objWizard",
        lines: "dialogueWizard",
        start: ("cinder", "Give"),
        quests: &[
            Quest {
                name: "cinder",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2, 3, 4],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[5, 6],
                        next: None,
                        requirement: Some((18, 20)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Drop(91, 1),
                                Reward::Drop(92, 1),
                                Reward::Drop(93, 1),
                                Reward::Feat(60),
                                Reward::Completed,
                            ],
                            then: Some(("star", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "star",
                states: &[
                    State {
                        name: "Give",
                        lines: &[7, 8],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[9, 10],
                        next: None,
                        requirement: Some((211, 5)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Drop(97, 2),
                                Reward::Drop(100, 2),
                                Reward::Completed,
                            ],
                            then: Some(("void", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "void",
                states: &[
                    State {
                        name: "Give",
                        lines: &[11, 12, 13],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[14, 15, 16, 17, 18],
                        next: None,
                        requirement: Some((214, 10)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 16.0),
                                    item: Some(179),
                                    free: false,
                                },
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[19, 20, 21],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objHopFrog",
        lines: "dialogueJester",
        start: ("<noone>", "<noone>"),
        quests: &[],
    },
    Npc {
        object: "objGhost",
        lines: "dialogueGhost",
        start: ("horn", "Give"),
        quests: &[
            Quest {
                name: "horn",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2, 3, 4],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[5, 6, 7],
                        next: None,
                        requirement: Some((19, 2)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::SmallChest(16.0, 0.0),
                                Reward::Feat(64),
                                Reward::Completed,
                            ],
                            then: Some(("kapala", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "kapala",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 8, 9, 10, 11, 12],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[13, 14, 15],
                        next: None,
                        requirement: Some((48, 1)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (32.0, 0.0),
                                    item: None,
                                    free: false,
                                },
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[16, 17, 18],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objFoxmage",
        lines: "dialogueFox",
        start: ("poop", "Give"),
        quests: &[
            Quest {
                name: "poop",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2, 3],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[4, 5, 6],
                        next: None,
                        requirement: Some((8, 500)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (24.0, 0.0),
                                    item: None,
                                    free: false,
                                },
                                Reward::Feat(66),
                                Reward::Completed,
                            ],
                            then: Some(("brick", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "brick",
                states: &[State {
                    name: "Give",
                    lines: &[7, 8, 9],
                    next: None,
                    requirement: None,
                    random: false,
                    outcome: Some(Outcome {
                        rewards: &[Reward::Drop(23, 1)],
                        then: Some(("funny", "Give")),
                    }),
                }],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[10, 11, 12],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objFairyQueen",
        lines: "dialogueFairyQueen",
        start: ("coin", "Give"),
        quests: &[
            Quest {
                name: "coin",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2, 3, 4],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[5, 6],
                        next: None,
                        requirement: Some((111, 1000)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 48.0),
                                    item: Some(175),
                                    free: false,
                                },
                                Reward::Feat(62),
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[7, 8, 9],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
    Npc {
        object: "objDruid",
        lines: "dialogueDruid",
        start: ("torchbug", "Give"),
        quests: &[
            Quest {
                name: "torchbug",
                states: &[
                    State {
                        name: "Give",
                        lines: &[0, 1, 2],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[3, 4],
                        next: None,
                        requirement: Some((11, 2)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[Reward::Drop(99, 3), Reward::Feat(58), Reward::Completed],
                            then: Some(("seed", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "seed",
                states: &[
                    State {
                        name: "Give",
                        lines: &[5, 6],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[7, 8],
                        next: None,
                        requirement: Some((103, 30)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::Chest {
                                    at: (0.0, 32.0),
                                    item: None,
                                    free: false,
                                },
                                Reward::Completed,
                            ],
                            then: Some(("dino egg", "Give")),
                        }),
                    },
                ],
            },
            Quest {
                name: "dino egg",
                states: &[
                    State {
                        name: "Give",
                        lines: &[9, 10, 11, 12, 13],
                        next: Some("started"),
                        requirement: None,
                        random: false,
                        outcome: None,
                    },
                    State {
                        name: "started",
                        lines: &[7, 14, 15],
                        next: None,
                        requirement: Some((78, 1)),
                        random: false,
                        outcome: Some(Outcome {
                            rewards: &[
                                Reward::SmallChest(-16.0, 24.0),
                                Reward::SmallChest(16.0, 24.0),
                                Reward::Completed,
                            ],
                            then: Some(("funny", "talk")),
                        }),
                    },
                ],
            },
            Quest {
                name: "funny",
                states: &[State {
                    name: "talk",
                    lines: &[16, 17, 18],
                    next: Some("talk"),
                    requirement: None,
                    random: true,
                    outcome: None,
                }],
            },
        ],
    },
];

/// `HopFrog`'s trivia: the lines he opens with.
pub(super) const TRIVIA_OPENING: &[u16] = &[0, 1, 2, 3];
/// Each round's question and what he says to any answer.
pub(super) const TRIVIA_ROUNDS: &[(u16, &[u16])] = &[
    (4, &[5, 6]),
    (7, &[8, 9]),
    (10, &[11, 12]),
    (13, &[14, 15]),
    (16, &[17, 18]),
    (19, &[20, 21]),
    (22, &[23, 24]),
    (25, &[26, 27, 28, 29, 30]),
];
/// What a trader's three offers are drawn from.
pub(super) const TRADER_POOL: &[u16] = &[
    191, 216, 217, 219, 211, 214, 210, 213, 192, 215, 313, 314, 316, 317,
];
