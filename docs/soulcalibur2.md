# Soulcalibur II

The native prototype uses a US PlayStation 2 disc (SLUS-20643). In **Game data → Main game**, choose **Soulcalibur II (prototype)**, select your ISO or 7z archive and choose **Play** when conversion finishes. The converted files use about 1.12 GB. An archive needs extra space while it is unpacked.

`cargo run --release -- sc2 sc2.pak --sc2 "Soulcalibur II (USA).7z"` makes the same pak from the command line. Play it with `openkumite sc2.pak`. The logic is built from [game](../game/src/lib.rs).

The converter also creates an offline gallery. Open its `index.html` to inspect the export. The game only needs the `pack` directory. Keep disc images, extracted data and galleries private.

## Playing

Press Start, choose a mode and select a fighter. Mode Select, Game Settings, Character Select, Stage Select and the VS screen are laid out as in the US game, with its lettering, pictures and select stances. A pack converted before the lettering was added shows OpenKumite’s font until you convert the disc again. On the roster, use the first attack button (Square, or F for player one) to cycle full-detail costumes. Press Start to confirm. Player two defaults to the second costume when available. In Versus, both players can select at once. In Practice and Watch, select both fighters in turn. In the modes for two, and in Practice and Watch when Stage Selection is on, choose an arena with the directional controls and press Start to play. The other modes choose it themselves.

The global **Unlock All Characters** switch starts enabled and shows 24 slots. With it off, the picker starts with the 15 fighters of the US disc, and both cursors and team drafting skip the others. The places are those of the US game with everything unlocked. Lizardman, Assassin and Berserker can only be picked in the modes for two, Practice and Watch, as in the original.

| Mode | Available now |
| --- | --- |
| Arcade | Six preliminary opponents, a rival battle and Inferno |
| Versus | Two local players or two peers using rollback |
| Practice | The command list with its moves shown, attack data and the opponent’s drills |
| Weapon Master | Play missions, earn gold, buy weapons and unlock fighters |
| Watch | Two CPU players |
| Time Attack | Eight CPU matches with a cumulative clock and a best time per fighter |
| Survival | One round per opponent with partial healing and a running win count |
| Team Battle | One to three fighters against eight CPU teams |
| VS Team Battle | Two local players each draft one to eight fighters |
| Extra modes | The same modes with the weapons won in Weapon Master, and Survival's Death Match and No Recovery |

The Extra modes ask for a weapon after the fighter: Left and Right pass the ones you own, and all of them with the switch on. Fighters without weapon texts skip the choice. The weapons hang by themselves as in the original; their places were set by eye after stills of each fighter's. Stage Select has five more arenas in these modes, and Left and Right change an arena's look where it has several. A pack converted before the program's tables were added has no Extra modes until you convert the disc again. In Death Match the first blow or throw that wounds decides the match. That rule is ours: the program's own was not found.

With the switch off, the Extra modes, their arenas and the hidden fighters open one by one, by the conditions in the US program: runs played or won, and Weapon Master's missions. A CONGRATULATIONS screen tells each of them once, after the run or the mission that opened it. A save from an earlier version gets the notices of everything it has already won in a row. The Museum's films stay open from the start, and nothing is told about them.

For either team mode, Character Select first asks for the team size: Left and Right change it, Start confirms. Then choose the fighters in fighting order; the next place shows the fighter under the cursor. Each fighter can appear once per side. Back undoes your last pick, then goes back to the size, then asks whether to return to Mode Select. In VS Team Battle both sides share one size, and the places of the second team mirror the first; both are assumptions. The first fighter on each team starts the match. The winner keeps the remaining life for the next opponent. A new CPU team restores the whole lineup. Only two fighters are active at a time.

The ladders are the US program's own. Arcade's first six opponents are drawn from a list for each match, without the one kept for the seventh and those already met, and each is fought in the first of their preferred arenas that has not been seen. The seventh match is against the hero's [designated opponent](https://gamefaqs.gamespot.com/ps2/471044-soulcalibur-ii/faqs/23625) in [Ostrheinsburg Chapel](https://soulcalibur.fandom.com/wiki/Ostrheinsburg_Chapel), the eighth against Inferno. Time Attack's Standard, Alternative and Extreme have fixed opponents and arenas. Survival has 50 opponents, moves to another arena every five, and gives life back after each win by the opponent's number and the time left. Team Battle has five teams of three, the last with Inferno; its survivors keep their life as it is, while those of VS Team Battle get some back. After a draw in these modes the round is fought again with the life each came with, which is our reading: the program's own rule was not found. How hard the CPU plays on each stage and Inferno's behaviour are provisional. See the [US manual](https://www.videogamemanual.com/PS2/Soul%20Calibur%20II%20%28USA%29.pdf#page=6) for the original modes.

Time Attack counts live simulation frames at 60 Hz. Loading, round results and menu time are excluded. The character picker shows the selected fighter’s fastest completed run. It also shows the longest Survival streak. Records use `openkumite_pak_sc2-records`. An older `openkumite_save_sc2.json` is read until the first new record. Headless captures leave them alone.

Records in Options has the original's pages: how often each fighter was used, the matches of VS Battle won, lost and drawn, and a ranking for Arcade, each Time Attack, Survival and Team Battle. A list keeps one run for each fighter. Before anyone has played it holds the program's own times, from 20'07"65 on, each a minute behind the one before (three wins in Survival); a run counts when it beats its fighter's. The fighters who must be unlocked stand in the order of the program's list. Online matches are not counted. Survival runs kept by an earlier version have no time. The Extra modes have pages of their own once they are open.

After a run that is a new record its player gives a name of up to ten letters in one line at the top: Up and Down pass the letters, confirm takes one, back writes a space, the arrow takes the last one back, and E or Start ends. A blank name becomes the fighter's, and the count from 99 ends it too. In Arcade the ending goes on meanwhile. The other modes ask on the result screen. The ranking follows, from the last to the first, and the title screen.

A won Time Attack or Team Battle and every finished Survival run end with their result (`0x265698`, `0x268948`, `0x2682b8`): the run's first fighter alone in the arena they prefer, in the pose the program takes when it asks for performance 3, under the camera path `0x41b368` gives them. As in the original, the size of the last opponent moves the camera up or down. Survival lists whom the run beat and how often, in the ranking's order. Time Attack sets the time against the course's record, and so does every stage won on the way: the record's stages are kept in the save, and before anyone has finished the course they are twenty minutes shared out evenly. GAME OVER comes over the same pose; Start goes on. Not measured: how long GAME OVER stays by itself, how often the mode's name in the corner changes with the course's, and which music the ranking has, so the result's jingle is not followed by any. The two results of VS Battle and VS Team Battle are missing.

Movement follows OpenKumite’s controller bindings. The first three buttons are horizontal attack (A), vertical attack (B) and kick (K). The fourth is guard (G). Directions are relative to the opponent. Start pauses or resumes outside Time Attack and Survival. If the game pauses on losing focus, press Start to resume in any mode. At a match result, press Start to continue. Back returns to character selection.

| Input | Behavior |
| --- | --- |
| Direction + A, B or K | Directional strike |
| Tap the same direction twice, then attack | Running attack, including directional A+B, A+K or B+K where supported |
| Hold down + G, release G and attack while down | Crouching attack |
| Release down + G and attack as the fighter rises | Rising attack |
| A+B, A+K or B+K | A simultaneous attack or stance. Direction matters. |
| Down, down-forward, forward + attack | Quarter circle forward. Reverse left and right for the opposite direction. |
| Hold forward + B with Raphael | Enter Preparation. Press A, forward + A, B or K for different follow-ups. Tap up or down after entry to sidestep. |
| Hold back + B with Mitsurugi | Charge the vertical attack. A tap or early release deals 42 damage against Taki in Practice. Holding through the release window deals 55. |
| G during startup | Cancel into the recovery animation when the move allows it |
| Forward + G or back + G | Attempt a high/mid repel or mid/low parry |
| Up, up-forward or up-back + G, then A, B or K | Jump straight, forward or backward. Try attacking early and again on a later jump after eight ticks. |
| A+G or B+G | Grab an opponent in reach. Their facing determines a front, side or rear throw. Tap the matching A or B to escape a front or side grab. |
| Forward, forward + B+G with Taki | Attempt her running command throw. |
| Down, down-forward, forward + A+G or B+G with Kilik | Start a crouch dash into a command throw. Talim also has a throw on the B+G sequence. |
| A+B+K | Soul Charge. It grows from yellow to green to blue, and strengthens the next blow that touches the opponent. G early in it gives it up, later it keeps what was gathered. |
| Forward or back when down | Roll in that direction and stand. G or up starts a normal recovery. |

For Mitsurugi, try A twice, B twice or K followed by B. Release the button between taps. Forward + A+B followed by A and back + A+B followed by A lead to different attacks. Try down + B+K followed by A, then delay A to change the follow-up. Neutral A+B has a second active window. G can cancel a basic slash during startup.

The US action programs supply the button combinations, ranges of frames, destination moves and starting frames of recognized transitions. The reader also handles some holds, releases, changes of direction, distance checks and stance loops. Of the registered transitions, 119 require a button or chord to stay held for a minimum time. Releasing one button resets its counter. Player inputs and CPU programs use the same checks. It skips unsupported script operations. The US pack test finds 2,417 input bindings, 5,434 transitions and 4,039 action records across 22 independent styles. Several records can describe different phases or variants of one move.

To audit remaining gaps, set `OK_SC2` to the converted US pack and run `cargo test --release -p soulcalibur2_pak --lib us_move_coverage -- --ignored --nocapture`. It lists local action rows with damage outside the loaded strike graph for each style. Of 1,090 such rows, 476 reuse a known motion. Rows may include alternate hit properties, scripted events and unused variants. Several records can belong to one move.

Try these strings in Practice. Directions are relative to the fighter. A comma separates presses, a plus sign means press together, and brackets mean hold. Damage is from the US Practice tests against Taki at the recorded starting distances. A sequence landing against a stationary opponent does not establish that it is inescapable.

| Fighter | Input | Result |
| --- | --- | --- |
| Talim | Down-forward+B, forward+B | Release B early for an airborne follow-up and 49 total damage. Watch the defender rebound before settling on the floor. |
| Talim | Down-forward+B, forward+[B] | Hold the second B through the charge to catch the landing for 68. |
| Xianghua | Down-back+K, slide to A, A | The automatic third hit brings the total to 60. Add B for 88, K for 85 or up+B or down+B for 89 from opposite sides. |
| Nightmare | B+K, then A, B or K | Neutral stance deals 27, 42 or 18. Up, down and back with B+K enter other stances. |
| Mitsurugi | Down-back+B | Tapping and holding use the same motion with different timing. Holding delays the hit to tick 41. |

The loader reads contiguous speed changes from motion entry through the return to normal speed. It maps hit windows, hand poses, root movement, branches and recovery onto the same fixed simulation clock. Releasing a charge carries the motion frame into the next variant. Conditional speed changes remain unverified.

### Soul Charge

Every style's action 137 holds the motion, and the US program the numbers. The charge is yellow up to tick 30, green up to tick 74 and blue after that. It lasts 1.5 s when yellow, 1.5 to 3 s when green and 3 s when blue. A blow with a green charge deals 100 to 129% damage. A blow with a blue charge deals 150%, counts as a counter hit, and passes a guard if its hit record is marked for that. The first blow that touches the opponent uses the charge up, guarded or not. A fighter who gathers or holds a charge takes blows as counter hits.

A blow deals 120% as a counter hit, 105% from the side and 110% from behind. Everybody has 240 life, as in the running US game.

The CPU does not charge. The glow is drawn after films of the US game, and the original also darkens the arena.

### Attacks that deflect by themselves

22 attacks and stances of ten styles turn blows away for some frames, as their scripts say: with Xianghua, Raphael and Talim some turn vertical blows, with Sophitia, Ivy, Nightmare and Cassandra horizontal ones, and Astaroth and Berserker turn any high or mid blow. The attack goes on and the opponent is thrown off. Raphael's stances only let the blow pass. Two blows of the same direction that land in the same tick clash: neither fighter is hurt. Each then plays one of four recoveries, which the styles' scripts choose by the family of the blows and by how strong the opponent's was (up to 3, or from 4 on, a charge included). After vertical blows the one that met the stronger swing is free 15 ticks later; after the other family both are free at about the same time. The stances of Voldo and Yoshimitsu that let blows pass are missing.

### Yoshimitsu's taunts

K+G only selects: on its first tick it goes over to one of two poses. When his forward or diagonal K+G grab lands, the next three taunts of the round are special ones, drawn from ten others. Six of these attack, for up to 55 damage, and one lets blows pass through him. His scripts hold the counter and the ranges of the draw. The original also has shorter lists for three states that only its native code sets; those are not used here. The draw comes from the state of the fight, so it is the same for both players online.

### Hit reactions and throws

The simulation reads the 676-row reaction table from the shared motion bank. Each hit selects a normal or counter-hit row, then the defender’s posture and facing select the reaction. Hits, launches, air hits and blocks have separate movement data. The defender can land, stay down for a short time or roll up. Wall contact limits travel. Going over an open edge can end a round. Practice keeps both fighters in the arena.

In Practice, try Mitsurugi against Taki at Eurydice Shrine. Down-forward + B launches her, down + K knocks her down, and neutral A+B can hit again while she is airborne. On the US PS2 Practice screen, A+B deals 23 and then 29 damage. The second hit deals 70% because Taki is airborne. A buffered attack can interrupt the tail of a successful launcher. The down-forward + B follow-ups A, B and K produce totals of 42, 45 and 43. The US Practice capture put Taki’s hips at a peak of 2.17 m for down-forward + B and 3.145 m for A+B. The test also checks horizontal travel to first landing. The launch calculation also uses hip heights throughout the fall. Other matchups still need independent comparisons. Mitsurugi’s down + A exposed a near miss when the sword was treated as a line. Weapon segments now have an estimated 30 mm contact radius.

The US pack tests play 176 combinations of attacker and victim clips through their final frames. These include both front throws, both sides and the rear for each of the 22 styles, plus recognized command throws, stance reaches and throws that follow a successful strike. A separate test checks 202 standard throw attempts from both starting sides, including repeated entries in the command list. The engine reads the throw destinations for each hand and angle from the style’s scripts. Necrid’s front A+G and B+G use actions 172 and 176, as observed in US Practice. Side and rear catches orient the paired motions along the contact line.

Taki can grab from Possession. Voldo can use K+G or grab during Caliostro Rush. Release both buttons within the first eight frames of the reach for the short version. Kilik’s 236A+G and 236B+G can also enter their throw chains when the button press comes just after the dash starts.

Astaroth’s 2A+G, 2B+G, 3A+G and 3B+G and Berserker’s 3A+G and 3B+G catch a crouching target. They miss a standing opponent. The CPU considers the target’s posture when choosing between standing and low grabs.

Mitsurugi’s B+K and A+K can both enter a paired sequence after a close hit. In Practice against Taki, A+K deals 58 damage. Holding forward at impact selects a different throw for 63 total. A block, miss or trade prevents the catch. The two bodies share an origin and slide together against walls. The camera tracks the upper and lower bounds of both poses during the throw. The seven-tick escape window, unbreakable rear catches, recovery timing and camera path are native approximations. The paired scripts include conditional transitions for Sophitia, Kilik and Talim. The [command guide](https://gamefaqs.gamespot.com/ps2/471044-soulcalibur-ii/faqs/18787) helps identify input sequences. Other conditional grabs still need decoding.

### CPU opponents

The CPU reads each style’s command directory, timed controller inputs and preference tables from OLK group 1. It chooses among recognized sequences using the recorded range and startup, mirrors left and right for the other side and plays each input through the same simulation as a player. Hit stop pauses the sequence. Being interrupted cancels it. The two controllers have independent random streams.

Options → Game Settings has the US game’s difficulty, rounds, life, time, stage selection, help and subtitle settings with its values. The right-hand list shows the modes a setting changes. Character Change at Continue and Neutral Guard are left out until the game has what they switch. How the six difficulties map to the ten CPU preference rows is provisional; the CPU also advances one row per cleared encounter. On desktop, use `--cpu-level 1` through `--cpu-level 10` to set the level at launch.

CPU players can enter chained throws using the same directional sequences and button windows as a human, follow up launches, punish missed attacks, try to escape a grab and choose recovery rolls with room to land. Stance programs need a matching button, heading, startup and damage before the CPU can use them. The preference rows come from the export. Their mapping to difficulty levels and the decisions about timing, defense and spacing are estimates. Some conditional sequences and stance changes remain unsupported. Existing full exports already contain the tables.

When two blows reach the same fighter in the same tick of a 4-player fight, both wound, and the one that wounds more says how the fighter reacts.

A match at this computer draws its own random start, so the same pairing does not play out the same way twice. Online, everyone uses the room's.

## Scope

The game reads 24 fighter entries, their costumes, original compressed motion records, attack timing and damage tables, floor and wall triangles, terrain meshes and ADX music. Stage Select has the original's arenas in its order, each with its looks. `--arena N` also opens the other alternate versions among the 41 stage records. A match starts where the US program's table puts it: the direction and the middle of each arena, with 1.9 m on either side. Records 370 and 398 start along the deck instead. Record 398 uses the collision and distant corridors from its matching bridge in 370. Record 316 only supplies a platform, so the renderer uses the surrounding hall from 302 while retaining the platform and its effects. These reconstructions still need comparison with the PS2 in the corresponding modes. Four fighters lack an image in the main portrait bank. Their menu portraits are rendered from the corresponding disc models.

This is an early implementation. It has no verified PS2 gameplay parity. The command bindings cover a subset of moves. Complex stance transitions, charge variations, multi-hit scripts, launchers and juggling are incomplete. CPU decisions, attack reach, wall and ring-out behavior, camera and hit effects are provisional. Arenas blend, animate and scroll their lights, water and haze as their data says; the shine that a second pass adds to polished surfaces is approximated. Some weapon attachments, clothing and dynamic stage objects render incorrectly. Charade and Inferno rotate through borrowed disciplines with a provisional sequence. Weapon Master is a partial reconstruction. Remaining work includes complete mission conditions, named opponent and equipment choices, shop rules, console menu timing and broader combat measurements.

## Practice and replay

### Pause menus and Practice

Start opens the original’s pause menu; Triangle (or Escape) goes a page back. Every mode has the command list, Practice also Reset Positions, Practice Options and Character Select, Weapon Master Give Up. Exit returns to the title screen. Time Attack and Survival cannot be paused, as on the PS2: Start only asks whether to leave, and the fight goes on behind the question. The original’s Options (volumes and controller) are in OpenKumite’s own settings.

| Practice Options | Choices |
| --- | --- |
| Training Type | Free Style (a drill) or VS CPU |
| Free Style Settings | Stand and Crouch (Normal, Guard, Guard All, Guard 2nd Attack), Down, Jump, 8-Way Run, Attack, Guard Impact, and which controller moves the opponent |
| CPU Level | Easy to Extremely Hard, for VS CPU |
| Counter | None, or the first hit of a combo counts as a counter |
| Information Type | Full shows Attack Data, Simple the gauges and the hits’ heights, None only the gauges |

With Stand Normal a second controller can move the opponent. The original’s other kinds of counter (Run, Sidestep and Back Dash) are missing because the rules know one kind. How the drills are timed, and what Simple and None leave out, is provisional.

The command list has the eight categories of your US export: A, B, K, Throws and Misc. group the commands, Signature, Quick and Power repeat selected entries, and Help explains the signs. In Practice, Cross shows the chosen move over and over; Square hides its entry and Triangle returns to the list. The three bonus styles have no named list.

Try Taki's Misc. category. The Possession entries start by playing down, down-back, back before the attack. For Talim try A+B, then down-forward+A+B. Set the opponent to Guard 2nd Attack to check where a string can be blocked.

The Throws tab includes three attacks against a downed opponent. With Astaroth, press down + A for Dark Immolator. Press down + A+B or down + B+K for Burial. With Voldo, hold down-back + B through impact for Grave Robber. Practice puts the dummy on the floor for these entries and delays automatic recovery. P2 can still roll away or get up. During a match the target must still be down when the attack connects.

Playback uses the command’s recorded setup to position the dummy for close, side and rear attacks. With the default options, the dummy crouches during the two low throw demonstrations. A live P2 input or another dummy setting overrides this behavior. A moving or guarding opponent can turn before the catch. Some moves still require a manual setup, including knockdowns and incoming hits.

The US pack test plays 2,530 named entries from 19 styles on both sides, including repeated category entries. Each entry must begin an action, including a stance or throw attempt. The tests compare the opening actions of 29 entries and six wake-up attacks with PS2 observations. They also compare the full action sequences of 21 Maxi entries against US Practice, including 18 from the Misc. tab. The three downed-target entries also follow the observed strike and paired action sequences. Other lying poses, side angles and damage totals still need comparison. Timing and follow-ups for other inputs also need individual verification.

### Maxi’s loop stances

In Practice, open **A → 20** for the Serpent’s Pleasure cancel. Tap A+B without moving to keep the second attack. Tap a direction with A+B or during the first swing to cancel into Right Cross. All eight directions worked in the US recordings. From Right Cross try A for Tiger Pounce, B for Mark of the Beast or K for Water Slice. The neutral A,A string also enters Right Cross.

Use **Misc. → 1** for Dragon Bite, **5** for Dragon Pounce, **19** for Water Slice and **28** for Canyon Carve. The engine reads the stance attack destinations and input windows from the local pack. It keeps the pending input with the fighter, including during rollback. A sufficiently early button can replace the selected attack. A late button can start the next move in the string.

The comparison checks action order on both sides. The ten-tick buffer, the two-tick adjustment to the early B branch of Nunchaku Slap, hit stops and damage still need frame-by-frame comparisons. Other stance exits and held variations remain provisional.

### Attacks from the ground

Press the buttons while lying down, before the automatic rise. Practice begins these demonstrations on the floor. For the backward roll you can press back together with the chord or one frame earlier.

| Fighter | Command | Move |
| --- | --- | --- |
| Heihachi | B+K | Spring Kick |
| Heihachi | A+B | Rising Cross-Chop |
| Heihachi | Back+A+B | Backward Roll into Rising Cross-Chop |
| Kilik | A+B | Heaven Monument |
| Kilik | A+K | Rising Flare |
| Xianghua | A+B | Guei |

The starting pose matters. For example, hold down-back+A+B with Xianghua to cancel Reverse Shui Shian into a lying position. Release the buttons, then tap A+B to use Guei. Moves against a downed opponent use separate conditions.

As in the original, each round is called ("BATTLE 1", then "FIGHT!!" after a second) and nobody can move for 122 ticks. A round's result stays for three seconds, a knockout in Arcade, Versus, Watch or Weapon Master is replayed (the last 84 ticks at half speed), and the winner's scene follows after every round. Start skips the replay. Team and timed modes keep their normal pace. The live score, timer and controller state remain frozen while the replay camera moves. The US announcer bank supplies round numbers, fight starts, knockouts, ring-outs, time limits and mission results. The texts, their places, colours, growth and times are the program's own; the paths of the cameras are reconstructed.

A fighter struck in the air takes the reaction for it, and one who lands lies as the landing clip leaves them: face up or down, head to or from the opponent. The rise and the roll that follow start from that pose (rows 967–972, 981–984 and, turned round, 989–992).

A throw takes the two from where they stand to their places in its clips in six ticks.

The camera turns about the two until no wall stands before them. Where no turn frees the view, the picture begins behind the wall.

A lost Arcade match can be continued while the count runs from nine to zero, 90 ticks a number; Start plays the same match again. A versus match asks the same of its players and then returns to Mode Select. The other modes go on by themselves.

Each arena has the track and title the program gives it. Arcade's seventh match has a track by its opponent instead. Which of the last two arenas' tracks a Weapon Master mission uses is provisional.

## Weapon Master

The screens, their texts, colours and places are the original's. New Game asks for the player's name, tells the opening story, shows the tutorial's pages, asks for a fighter and tells the first chapter. It erases the saved game, and says so before it does. Continue goes on with the saved game and stands in the menu once there is one (the original shows only one of the two). The World Map has the chapters that are reached; Cross goes to a chapter's own map, Square reads its scenario again. On an area's map the directional controls follow the open roads, also into the next chapter, Cross opens a mission's explanation and Triangle goes back. Left and Right there change to the Extra mission once it is open. Every arena has its sign, red until the mission is cleared and blue after that. Paks made before the program's tables were kept show the places in a row, without roads and ranks, until the disc is converted again.

Start opens the Command Menu on both maps: Weapon Select, Character Select, Shop and Exit, which asks before it returns to the title screen. A shop sells its chapter's weapons for all the fighters who can be chosen; what is owned is sold out. Progress is saved by itself after each change, so Save Data is left out. The shop records list 393 weapon offers in 16 chapters. The mission tables also award 13 weapons, including one for Xianghua that no shop sells. Existing saves receive prizes for missions already cleared. Progress, gold and equipment are saved in `openkumite_pak_sc2-weapon_master`, separate from Arcade records. An older `openkumite_weapon_master.json` is read until the first new save.

The class rises at the experience the original asks for, from 1,500 for the second level to 7,000,000 for the 98th. A lost mission still gives 100 of each, as filmed in one mission; whether every mission gives the same is not known. In three missions each won round doubles the gold and asks whether to go on; who then loses gets nothing.

The first mission is the original's lesson. The teacher asks for a landed A, B and K, a guarded attack, some running, a throw, an attack for the teacher to repel, a Guard Impact and a Soul Charge (A+B+K). While a text is new the clock stands still and Start skips it. How long the teacher speaks and how far one must run are estimates.

Opponents come from the US program's cast: fighter, outfit, name and title; the mission gives their weapon. A pack made before it held the program's tables keeps the earlier stand-ins, without names.

The converter supplies the chapter text, 58 locations, 116 objective descriptions and 228 weapon entries. Weapon models and contact rigs change with equipment, and so do the weapons' effects, read from the program's list on the disc: damage given and taken, life absorbed, returned, gained or lost by the second or the swing, blows that pass a guard or always count as counter hits, and what a Soul Charge does. Those that make a charge easier to reach or change when blows clash have no effect yet. Other modes fight with plain weapons, as the original does. Mission rules include ring-outs, wall and airborne combos, timed hit goals, Guard Impact, poison, wind and bombs. The US pack supplies the battle lists, timers, base rewards and room layouts for normal and Extra missions. In a dungeon the directional controls move through cleared rooms or point at a neighbouring one, and Cross fights there. Only the rooms beside the cleared ones are seen. Health carries to the next room and the room rewards are banked on clearing the boss. Triangle asks whether to leave.

The PCSX2 Practice measurements and the mission table checks are separate. The [strategy guide](https://www.piggyback.com/en/wp-content/uploads/sites/7/2020/04/SCII_E_SamplePages.pdf#page=5) lists 400 EXP for the first locations. The port uses the US mission table value of 380. Some named enemy assignments, random pools, stage variants, dungeon modifiers, healing and tutorial steps are provisional. Shops currently cover weapons only. The [US manual](https://www.videogamemanual.com/PS2/Soul%20Calibur%20II%20%28USA%29.pdf#page=9), [campaign guide](https://gamefaqs.gamespot.com/ps2/471044-soulcalibur-ii/faqs/29273) and [unlock guide](https://gamefaqs.gamespot.com/ps2/471044-soulcalibur-ii/cheats) describe the console progression.

## Four players and online

Mode Select → **4 Players** has 2 vs 2 and a free-for-all at this computer, and 1 vs 1, 2 vs 2 or a free-for-all online. The original game has none of these.

- **At this computer**: one to four players, each with a pad (two can share the keyboard). The computer plays the seats nobody takes, at the level you set.
- **Online**: one player hosts a room and gives its code to the others, who choose Join a Room and type it. Each computer plays one seat. All need the same disc’s files, the same version of the game and the same [matchbox](https://github.com/johanhelsing/matchbox) server, set in the Server row. There is no public server: run `matchbox_server` on a computer all of you can reach.
- **At the table** the directions choose a fighter, the first attack button moves to the next seat (in 2 vs 2 the first two seats are a team), Kick is Ready and Back leaves. The match starts when everyone is ready, in an arena drawn by lot.
- **The rules** are the game’s own. Everyone faces the nearest enemy and only strikes that one. TARGET (R3 on a gamepad, Tab or O on the keyboard, a button of its own on a touch screen) turns to the next enemy and stays on it until it is out of the round or TARGET is pressed again; "TARGET" in your colour shows over its head. Partners cannot hurt each other. Whoever is out of life or out of the ring is out of the round, the last team standing wins it, and two rounds win the match. When the time is up the most life wins.

These matches count in no records and earn no gold.

## Versus with rollback

Both players must use the same build, pack, fighters, costumes and arena. On desktop, run the host command on one machine and the guest command on the other. Each player uses the first local controller. Use a private room code.

```sh
target/release/openkumite --sc2 "$OK_SC2" --vs --p1 MITSURUGI --p2 TAKI --arena 20 --online CODE --host-room
target/release/openkumite --sc2 "$OK_SC2" --vs --p1 MITSURUGI --p2 TAKI --arena 20 --online CODE
```

For direct UDP, replace the room flags with `--net-local 26841 --net-peer 127.0.0.1:26842 --net-player 0`. Reverse the ports and use player 1 on the other process. Replace loopback with peer addresses for LAN play.

On native builds add `--save-replay bout.okr` to local or network Versus. Use a new path. Replay with the same lineup and `--play-replay bout.okr`, omitting networking flags. The file contains a pack and lineup fingerprint followed by confirmed controller inputs. Recording is bounded to 7,200 ticks. A direct TCP spectator can join with `--spectate 127.0.0.1:26843` if one player supplied `--spectator-bind 127.0.0.1:26843`. Use loopback or a trusted LAN. The spectator feed is unencrypted and has no access control. A late viewer starts at the first input.

[Cross-fight](https://github.com/openkumite/ok_crossfight_pak_builder/blob/main/docs/crossover.md#soulcalibur-ii) supports mixed games and up to four local players. Its network mode is two-player.

## Checking PS2 measurements

```sh
OK_SC2=/path/to/pack cargo run --release -p soulcalibur2_pak --example sc2_compare
```

The default run checks [95 command and combo cases](../game/examples/sc2_us.json) and 45 [starting roster cases](../game/examples/sc2_starters.json) from US Practice at the shrine. The roster checks use A, B and K from each starting fighter against Taki. The optional `fighters` pair on an individual case overrides the suite pair. The PS2 HUD supplies damage, and the observed motion rows identify contacts and reactions. The input durations are replay values. Capture jitter prevents a frame-exact timing claim. Air tumbles can also vary between PS2 runs. The tool checks the ordered contacts, reaction rows, damage and selected launch peaks and landing distances. It prints observed contact ticks. Only fields supplied in a case are scored. Send an additional JSON file after `--` to test a different matchup. Each input segment contains duration, player one direction and buttons, then player two direction and buttons. Directions use the physical keypad, with 5 neutral. A, B, K and G use bits 1, 2, 4 and 8. Optional `ticks` are counted from one. Each optional `joints` entry supplies `frame`, zero-based `seat` and `index`, a world-space `xyz` triple and `tolerance` in metres. The program exits unsuccessfully on any mismatch.

### How eight-way movement works

A short input and a held direction can start with the same pose and produce different travel. For example, from player one's starting side, tap Up and release. Mitsurugi finishes a sidestep even with the stick at neutral. Hold Up instead and he starts circling. Attacking or guarding can interrupt the movement. When crossing the arena, forward and back follow the camera. Passing under an airborne opponent can still switch sides.

The [movement code](../game/src/rules/movement.rs) uses the local action bank of the current fighting style. These are the observed US Practice paths. The six lateral directions in the last row include the diagonals.

| Input | Opening | Short release | First run stride | Sustained stride |
| --- | --- | --- | --- | --- |
| Forward | 48 | 50 | 61 | 62, 63 alternating |
| Back | 49 | 51 | 67 | 86 |
| Lateral | 68–73 | 52–57 | 74–79 | 88–98, even rows |

The US executable (`SLUS_206.43`) reads the movement and attack rows separately at `0x16f130` and `0x16f154`. The lookup around `0x171424` masks the local row to 12 bits and indexes 96-byte records. A row number and a motion clip number have different meanings. For example, rows 62 and 63 select different windows of the same clip. The action record supplies the window, playback percentage and duration. The script supplies additional speed and steering choices. The script selects a different rate within 1,400 mm for the standard sidestep and 2,500 mm for sustained backward movement. Some changes of direction carry the current stride phase into the new clip. Mitsurugi's initial lateral target is 160% at long range and 123.5% close up. Taki's corresponding targets are 151.5% and 116.25%.

The reference comes from 64 local trials on the US PS2 version in PCSX2. For each trial, compare the latched direction, action row, local tick, motion phase and positions of both players. Measure travel from the first directional input. Measure separation between the two player centres. Counting displayed frames alone misses action transitions during a held input.

The table gives displacement in metres eight ticks into the first run stride, with Mitsurugi facing Taki at Eurydice Shrine. Starting separation was about 1.77 m. A lateral hold spends five ticks in the opening row. Forward and back spend twelve. Values are rounded to the nearest millimetre.

| Input | PS2 | Native |
| --- | ---: | ---: |
| Forward | 1.019 | 1.008 |
| Back | 0.448 | 0.448 |
| Up | 0.702 | 0.701 |
| Down | 0.700 | 0.699 |
| Up + forward | 0.761 | 0.761 |
| Down + forward | 0.759 | 0.759 |
| Up + back | 0.520 | 0.515 |
| Down + back | 0.514 | 0.513 |

The following tests check movement independently of the attack and combo comparisons. They require a local US export.

```sh
OK_SC2=/path/to/pack cargo test --release -p soulcalibur2_pak --lib movement::tests -- --include-ignored
```

The opening measurements do not establish full parity. Steering, the hand-off between clips and how a running fighter pushes the defender remain approximations. For example, eight ticks into row 62 the PS2 fighters were about 0.80 m apart and the native pair was 0.65 m apart. Short sidesteps can also end closer to the starting point. The tests cover sampled directions and attack interruptions. They do not exhaust every style, wall contact or cancel window.

## Movies and Arcade endings

On the title screen, press Left or Right to choose the console or Arcade opening. Press Guard (Circle, or B on the default player one keyboard) to watch it. Start still opens mode select from the title.

Weapon Master's opening follows New Game, and its ending with the staff roll follows the first clear of the last chapter's last mission. Both play the program's own timetables, need a pak made since those are kept, and can be seen in Museum → Demo Theater with the three films (`--movie 0` to `4`). The staff roll's layout is read from the program and was not compared with a picture of the original.

Clearing Arcade plays the shared finale. For 20 fighters, the game then shows the two original illustrations and English text from the US pack. Inferno, Lizardman, Assassin and Berserker have no individual page set on this disc. GAME OVER, the ranking and the title screen follow.

During playback, Start skips the current item. Back leaves the entire sequence. Use Left and Right to turn pages or wait for automatic advance. The engine decodes the movies and their stereo ADX soundtracks locally. An existing complete pack works without another conversion. The times and fades of an ending's four captions and two pictures were measured with Talim's in the original. The background track is provisional. The original then announces what the run has unlocked, which is still missing.

## Entrances and victories

A new match opens with the VS screen: both fighters look at you in the dark, then turn their heads to each other. Its picture and light are the original's, the pose is rebuilt from its look. Then follows an arena view and each fighter’s entrance. Press Start to skip to the fight. Practice opens immediately. Replacement team members and the next Survival challenger skip the sequence. The timer and CPUs stay stopped during these scenes. Start skips a winner's scene, too.

The action programs in the existing US pack supply 60 entrance choices and 114 victory choices across 22 disciplines. Mitsurugi’s first entrance was checked against action 0x1002 in the US game. Mimics use the active discipline. The engine reads timed voice events from the presentation action’s VTB group and plays available English clips from the matching sound banks. The mimics do not borrow another fighter’s speech. The game shows an English subtitle when the recording labels match a complete entry in the fighter’s text table. Fighter selection calls, attacks and damage reactions use the original samples. Combat cue selection, the camera path and take selection are reconstructions. Some motions have no mapped dialogue. Full subtitle coverage, lip sync and special rival scenes remain open.

The camera follows the torso during upright entrances and pulls back for inverted poses. Mitsurugi, Taki and Xianghua have individual camera paths for selected takes. The angles and timing are estimates from reference frames. The root motion follows the walkable floor and solid walls. Foot placement, hair motion, floor lighting and shadow height follow the presentation pose without moving the fighter in the simulation.

Mitsurugi’s first sword draw uses the wrist targets in motion channels 23 and 24. The shared two-bone solver adjusts his arms while preserving wrist rotation and weapon attachment. The shoulder-relative wrist positions match the US PS2 pose at ticks 45, 84 and 123. These keys also appear on motions where the game leaves the arms alone. The correction applies only to the verified entrance.

Costume joints use their named shoulder and hip interpolation weights and half-angle elbow and knee hinges. Shoulder plates bend in rows using the swing limits stored in the model. Their contact with the upper arm and response to gravity are approximations. Axial twist along the arm and thigh is estimated from the parent’s rotation. These mesh adjustments leave gameplay and collision unchanged.

## Lighting and surfaces

The stage preview and fight use the shared renderer’s PS2 color mode where supported, with filtered mipmaps for tiled surfaces. The decoder now preserves both the upload rectangle and displayed dimensions of rectangular 4-bit textures. Existing packs work without another extraction.

The renderer shades each visible pixel using the animated normals, the arena lights and the camera direction. A fighter crossing a painted pool of light picks up the local brightness from five samples of the floor mesh. Missing light records use a neutral fallback. Gloss maps retain their colors at a distance even on matte areas.

The US castle uses different flags for its active lights. Where an arena supplies a valid haze range, the renderer takes the horizon color and distances from its lighting header. The castle metalwork, blue temple tiles, gold pillars and horse reliefs use their secondary channel for gloss. The renderer blends mist and water over the solid scenery and adds light from moving torch flames. The flames use the local 32-frame sheets. With enhanced graphics the changing warm fill reaches both the moving fighter and nearby floor surfaces, including the hall around the alternate platform. Their playback speed, glow intensity and the mapping of atmospheric layers are estimates. Some stage controllers still have no native equivalent.

The skeletal reader applies the original rest orientation to facial joints before posing the head. This keeps the eyelids, cheeks and jaw aligned with the eyes and mouth. The renderer estimates jaw opening from the selected voice recording and adds blinks and pain expressions on compatible face rigs. These are procedural approximations.

Costume rendering uses the original texture binding to distinguish gloss from coverage. This keeps low-gloss clothing and armor solid while preserving gaps between hair strands and around decals. When multiple images share the same graphics memory addresses, the page and local image number distinguish them. Extended material commands set the highlight strength and width. Skin uses softer highlights and a warmer transition into shadow. The engine estimates which materials are skin from their light coefficients because the commands do not name them.

The renderer bends the original head-attached hair chains after posing the fighter. Tied hair follows gravity and head movement, while short fringes keep more of the authored style. The effect uses the round clock, so pause and hit stop leave the hair in place. Head, torso and shoulder collisions are approximate. Only costumes with identified swing joints have this motion.

The US outfits include chains for belts, coat tails, sashes, sleeves and loose panels. The renderer reads the lengths and angular stops on 409 joints across 28 outfits. Their ends follow the wearer's movement, gravity and nearby legs. Pausing freezes the joints. A seek skips the accumulated motion and starts from the new pose. The spring response and leg clearance are estimates. Clothing does not change an attack or hurt volume.

The short pleated skirts on Sophitia and Cassandra start flat in the model data. Their panels now hang from the waist and lift over a moving thigh. The drape is an approximation and can still clip in extreme poses.

Each frame the GPU projects the posed bodies and weapons along the main light. It keeps the highest and lowest surfaces along each ray. This allows shadows to land on the actual steps and platforms, darkens contact at the feet and lets a weapon cast a shadow on its owner or the opponent. Transparent areas of cutouts let light through. This pass is opt-in for games that animate their meshes in world space.

Eurydice Shrine also uses a softened planar reflection on the two marble tile materials. This is a visual enhancement. The reflection plane, shading, distant haze and lamp selection are estimates. Other arenas keep their baked surfaces and use the same new light and shadow pass.

Use `--look original` to turn off the extra shrine reflection and automatic anti-aliasing. `--aa off|2x|4x` overrides the sample count where supported. The automatic setting requests 4× on desktop hardware up to 1080p and otherwise follows the engine’s GPU recommendation. `--shadows soft` requests the larger shadow map.

## Foot placement and combat effects

Wall contact sweeps a disc along the fighter’s path and checks the rounded ends of solid segments. The earliest contact determines the slide, including a second wall at a corner. When one fighter is pinned, the other takes the remaining separation. Open edges still allow ring-outs in combat.

The simulation measures the body's resting height with the selected discipline, including borrowed styles. At close range it separates grounded shoes along the line between the fighters. The renderer evaluates the actual costume's skinned shoe vertices and uses the shared two-bone solver to place each supporting leg on the visible surface. The collision floor remains authoritative at ledges. A lifted foot can still leave the surface during a kick or jump.

Combat reads 17 defensive spheres from each body and the attack shapes from the equipped style. The full 32-bit attack mask can select several limbs, weapon edges, tips and secondary attachments at once. The simulation sweeps each active shape against the moving opponent’s spheres. Strikes follow the heading they start with. The skeleton already contains the turn, so rotating it by the motion heading again points some kicks backwards. Planted shoes separate according to their overlap in three dimensions. Throws check the grabbing hand and arm shapes. The renderer takes trails and hit effects from the same poses. The sweep, guard response, optional attachments and timing still need comparison against the original. A valid shape on a move does not establish that its reach matches the PS2.

A brief tap during hit stop is buffered with the direction at the time of the press. For Voldo, try A,A, A,B or A,K. Kilik’s A+K and forward+B+K and Xianghua’s B+K have separate contact windows in one motion. For Mitsurugi, tap K then B quickly. Hold Down through the kick for a different second hit. At the measured shrine distance the neutral string does 64 damage and the low variation does 41.

Mitsurugi’s down-forward+B launcher followed by B,B gives 33, 12 and 11 damage in US Practice. The comparison checks the second lift against the measured 2.97 m peak. Count airborne hits separately from grounded hits in a string. The engine uses 70%, 60%, 50% and 45% for successive air hits. Later hits keep the last rate pending additional measurements.

For Kilik against Taki, try an up-run B (Raven Slaughter) into A+B (Phoenix Roar) from about two metres. Two US Practice recordings showed the launcher and five staff hits for 79 total damage. The last hit displayed 7 at 47%. The native model applies the 5% flank bonus to follow-ups from the observed front launch, carries fractional damage between those hits and rounds the individual HUD value separately. In Practice, touching an open edge during a juggle no longer refills the defender’s health. The test also resumes the sequence from a snapshot after the fourth hit.

The lift and horizontal speed of repeated hits are estimates from these recordings. The engine still shares a tumble animation across several PS2 reactions. Input timing, the exact contact frames, other launch directions and longer air strings need more comparisons.

Kilik’s rising B against Taki illustrates why landing time matters. At about 1.28 m in US Practice, the launch deals 32 damage. Taki’s hips rise to 2.17 m, fall to 0.52 m at frame 44 of the reaction and reach 0.23 m at frame 46. A buffered A+B (Phoenix Roar) starts during the fall. Its first three swings miss in this setup. A later swing can catch her as she gets up. The first active frame of an attack against an airborne target checks the current pose. Later frames also check the path between poses. The first frame of a prone landing requires a move that can hit a grounded opponent.

In US Practice against Taki at 1.27 m, Kilik’s forward+A+K lands six hits for 67 damage. Seung Mina shares the staff stagger. The duration of the initial recoil is estimated. Kilik’s down+A+B turns the body and weapon by 20 degrees during its first swing and lands four hits for 60 damage. The measured turn is local to that action. It leaves the direction of travel unchanged. On a hit or miss branch, collision testing now includes the end of the current swing before switching animations. Kilik’s forward+A+B lands all five hits at 1.27 and 2.97 m and only the final blow at 3.98 m. Around 3.12 m the native engine still takes a different second attack branch in some trials. The exact distance threshold needs further comparison.

Practice shows the attack level for recognized target masks and the dealt damage. Mitsurugi's opening horizontal, vertical and kick were checked against Taki in the US disc's Practice mode. They show High 13, Mid 17 and High 14 respectively. Grounded Practice attacks deal full damage. Other scaling rules, hit timing for the rest of the roster and the effect choreography still need verification.

A landed strike lights both nearby fighters. Blocks and deflections use a smaller flash. The 2.8 m strike radius and 1.28 m clash radius approximate the light falling on the costumes. The light does not change collision reach.

The life bars, round markers, name sheet, timer frame and particle textures are loaded from the local pack. The gauges' places and the letters are the original's; light response and emitter timing are reconstructions. The game now checks for the two existing interface records used by these effects when validating a pack.

## Local checks

A desktop build accepts an existing pack directly.

```sh
cargo run --release -p openkumite --bin openkumite -- --sc2 "$OK_SC2"
target/release/openkumite --sc2 "$OK_SC2" --watch --p1 MITSURUGI --p2 TAKI --arena 48 --frames 267 --shot fight.png
target/release/openkumite --sc2 "$OK_SC2" --practice --p1 MITSURUGI --p2 TAKI --p1-costume 1 --p2-costume 2 --arena 20 --frames 1 --shot practice.png
target/release/openkumite --sc2 "$OK_SC2" --practice --p1 MITSURUGI --p2 TAKI --arena 20 --attack 2 --distance 1.55 --frames 11 --shot high-kick.png
target/release/openkumite --sc2 "$OK_SC2" --p1 TAKI --p2 RAPHAEL --arena 90 --intro --take 2 --frames 290 --shot temple.png
target/release/openkumite --sc2 "$OK_SC2" --watch --p1 RAPHAEL --p2 TAKI --arena 328 --frames 165 --shot torches.png
```

A picture is 640x480 unless `--size WxH` says otherwise. Use `--fight` to bypass the menus in an interactive session. Use `--title`, `--modes`, `--select` or `--stages` with `--shot` to inspect a menu. The `--arena` argument takes an OLK record number. Costume numbers start at one.

For a timed run use `--time-attack` or `--survival`. Team modes accept `--team-battle` or `--vs-team` with `--team-size N`. Launching a team match directly fills the remaining slots in roster order. For example, to draft both teams by hand, run `target/release/openkumite --sc2 "$OK_SC2" --vs-team --team-size 4 --select`. `--variant N` picks the kind of a mode: 0 to 2 for Time Attack's courses, 3 for an Extra mode, 3 to 5 for the Extra Time Attack and Survival. Add `--cpu-demo` to a timed or team fight capture to drive both sides with CPU inputs.

The second capture reproduces the setup used for comparison with the US disc running in PCSX2 using software rendering. Check the altar direction, starting distance, framing, costumes, shadow contact and Practice counters. The PS2 reference is a quality target. Differences remain in lighting, weapon placement, materials, stage detail and the interface.

For local playback or a frame capture, add `--movie 0` for the console opening, `--movie 1` for the Arcade opening or `--movie 2` for the Arcade finale. Use `--ending --p1 MITSURUGI` to inspect an individual epilogue. For example, `target/release/openkumite --sc2 "$OK_SC2" --ending --p1 HEIHACHI --frames 920 --shot ending.png` captures the second illustration. Frame numbers are 60 Hz simulation ticks.

Headless fight captures skip the opening unless you pass `--intro`. Try `--arena 34 --p1 MITSURUGI --p2 XIANGHUA --intro --frames 195` to inspect the first entrance. Use `--victory 1` or `--victory 2` with `--frames` for a pose. The optional `--take N` selects a clip starting at zero. The interactive desktop launcher also accepts `--no-intro`.

To inspect a contact in a desktop capture, use `--practice --distance 1.43 --attack 2 --frames 13` with the fighters and arena above. The distance is in metres. Try `--attack 0` for the horizontal slash or `--attack 1` for the vertical slash. Add `--guard` for a blocking opponent. For a front throw, use `--practice --distance 1.0 --throw a --frames 50` or `--throw b`. The close-range options apply to headless Practice.

For the private tests set `OK_SC2` to an exported pack and `OK_SC2_DISC` to the source ISO. The installation test uses a temporary folder. It also checks that removing an action bank marks that copy incomplete. The private face test checks that different bones reconstruct the same mesh point along shared facial seams. The private command tests replay every loaded binding from both sides across 22 independent fighting styles. They also check both front throws per style. They also replay one tap for each of 686 distinct damaging standing entries. The opening or its automatic follow-up has to connect at one of the sampled distances against a stationary or moving opponent. This checks that a hit is possible. The exact range and timing still need comparison with the PS2. They check every loaded damaging action for a finite active shape, test close contacts and long-distance misses for the three basic attacks per style, and replay sampled Mitsurugi commands from both sides. CPU checks cover the preference tables, the original timing of AA and deterministic play when the controller polling order is reversed. Mitsurugi’s directional and follow-up selections were sampled in the original US game in Practice. Four turns also have a wrist or ankle position check against the game’s joint matrices. The US Arcade CPU also supplied reference action sequences for Xianghua’s tapped A+B and forward + B+K. The tests play her timed input programs and distinguish a held second hit from a release. Mitsurugi’s A+G and B+G throws deal 30 + 30 and 18 + 18 + 24 respectively. The private fighter tests sample actual costume soles over idle, guard, walking and attack clips on a 25 mm raised floor. They also check guard contacts, a simultaneous knockout and the Practice readout.

```sh
cargo test --release -p soulcalibur2_pak --lib soulcalibur2 -- --ignored --nocapture
cargo test --release -p soulcalibur2_pak -- --ignored --nocapture
```

Use a fresh save directory for the record test. The private mode tests exercise two independent controllers, the lead fighters in arena selection, replacements, the Arcade finale with its name entry and saving both records. The ordinary launch tests use synthetic pack inventories and require no disc.

## Hand motion

The renderer decodes the original five-finger motions from the shared hand bank. Each finger has a rotating base and two hinges. The opposite hand mirrors the rotations, keeping the costume’s own bone lengths. The hand motion runs below the wrist so it does not move the weapon or affect combat.

The default grip pairs for Mitsurugi, Taki and Xianghua were checked against the US game. Mitsurugi changes grip during his first entrance at tick 100. The renderer handles the corresponding timed gesture and return commands. Other styles currently choose a grip from the weapon attachment or a fallback pose. Some gestures and transitions still need verification.

## Weapon attachments

The motion header identifies which joint drives each weapon track. The renderer follows keyed attachments when switching hands, drawing a sword or moving a linked weapon. Taki’s sheath mounts use her chest and waist keys. Mitsurugi keeps his idle hip mount in motions that omit the sheath track. Unkeyed attachments can still use fallback hand placements. Existing packs already contain the motion headers.
