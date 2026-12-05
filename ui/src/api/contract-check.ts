// Vérification à la compilation : les réponses décrites par la spécification OpenAPI du bot
// (types générés par Hey API) doivent convenir aux types écrits à la main (types.ts) que
// les pages utilisent. `npm run check:api` régénère src/api/generated puis compile ce fichier
// (tsconfig.contract.json) ; il est exclu du `typecheck` ordinaire, le dossier généré n'étant pas versionné.

import type * as G from './generated/types.gen'
import type * as T from './types'
import type * as S from './types-site'

/** Erreur de compilation si `Server` ne convient pas à `Client`. */
type Fits<Server extends Client, Client> = [Server, Client]

export type ContractChecks = [
  Fits<G.GetMeResponse, T.Me>,
  Fits<G.GetJournalResponse, T.JournalResponse>,
  Fits<G.GetPermissionsResponse, T.PermissionsResponse>,
  Fits<G.GetConfigStatusResponse, T.ConfigStatus>,
  Fits<G.GetTicketsResponse, T.TicketsResponse>,
  Fits<G.GetTicketStaffResponse, T.TicketStats>,
  Fits<G.GetTicketLogResponse, T.TicketLog>,
  Fits<G.GetGuildHealthResponse, S.GuildHealth>,
  // Accueil en direct, cycles, équipes, membres, carte de chaleur.
  Fits<G.GetHomeResponse, T.Home>,
  Fits<G.GetCyclesResponse, T.Cycles>,
  Fits<G.GetCycleResponse, T.CycleDetail>,
  Fits<G.OpenCycleResponse, T.CycleSummary>,
  Fits<G.SetCycleWipeResponse, T.CycleSummary>,
  Fits<G.CloseCycleResponse, T.CycleSummary>,
  Fits<G.SetCycleGoalResponse, T.Goal[]>,
  Fits<G.ProposeServerResponse, T.Vote>,
  Fits<G.VoteServerResponse, T.Vote>,
  Fits<T.CycleOpen, G.CycleOpen>,
  Fits<G.GetTeamBoardResponse, T.Board>,
  Fits<G.CreateTeamResponse, T.Board>,
  Fits<G.EditTeamResponse, T.Board>,
  Fits<G.DeleteTeamResponse, T.Board>,
  Fits<G.JoinTeamResponse, T.Board>,
  Fits<G.LeaveTeamResponse, T.Board>,
  Fits<G.SetTeamCaptainResponse, T.Board>,
  Fits<G.RenewTeamResponse, T.Board>,
  Fits<G.JoinReserveResponse, T.Board>,
  Fits<G.LeaveReserveResponse, T.Board>,
  Fits<G.AutofillTeamsResponse, T.Board>,
  Fits<T.TeamInput, G.TeamCreate>,
  Fits<T.TeamInput, G.TeamEdit>,
  Fits<T.TeamJoin, G.TeamJoin>,
  Fits<G.GetMembersResponse, T.Members>,
  Fits<G.GetMemberSheetResponse, T.MemberSheet>,
  Fits<G.SetMemberSlotResponse, T.MemberSheet>,
  Fits<G.SetSteamHiddenResponse, T.MemberSheet>,
  Fits<G.LinkSteamForResponse, T.MemberSheet>,
  Fits<G.GetHeatmapResponse, T.Heatmap>,
  // Ops, absences, assiduité.
  Fits<G.GetOpsResponse, T.OpsBoard>,
  Fits<G.CreateOpResponse, T.OpView>,
  Fits<G.AnswerOpResponse, T.OpView>,
  Fits<G.CloseOpResponse, T.OpView>,
  Fits<T.OpCreate, G.OpCreate>,
  Fits<T.OpClose, G.OpClose>,
  Fits<G.GetMyAbsencesResponse, T.AbsencesResponse>,
  Fits<G.CreateAbsenceResponse, T.AbsenceCreated>,
  Fits<T.AbsenceCreate, G.AbsenceCreate>,
  Fits<G.GetOpsAttendanceResponse, T.Attendance>,
  // Alerte raid.
  Fits<G.GetRaidResponse, T.RaidBoard>,
  Fits<G.SaveRaidBaseResponse, T.RaidBaseView>,
  Fits<G.RaiseRaidAlertResponse, T.RaidAlertView>,
  Fits<G.RespondRaidAlertResponse, T.RaidAlertView>,
  Fits<G.CloseRaidAlertResponse, T.RaidAlertView>,
  Fits<G.SetRaidDefenseResponse, T.RaidDefense>,
  Fits<T.RaidBaseInput, G.RaidBaseInput>,
  Fits<T.RaidAlertCreate, G.RaidAlertCreate>,
  Fits<T.RaidAlertClose, G.RaidAlertClose>,
  Fits<T.RaidDefense, G.RaidDefense>,
  // Cibles de raid.
  Fits<G.GetCiblesResponse, T.CiblesBoard>,
  Fits<G.UpdateCibleResponse, T.CibleView>,
  Fits<G.SetCibleStatusResponse, T.CibleView>,
  Fits<G.SetCibleInterestResponse, T.CibleView>,
  Fits<G.ConvertCibleResponse, T.CibleView>,
  Fits<T.CibleInput, G.CibleInput>,
  Fits<T.CibleStatusInput, G.CibleStatusInput>,
  Fits<T.CibleInterest, G.CibleInterest>,
  Fits<T.CibleOpInput, G.CibleOpInput>,
  // Clans adverses.
  Fits<G.GetClansResponse, T.ClanBoard>,
  Fits<G.GetClanResponse, T.ClanDetailView>,
  Fits<G.CreateClanResponse, T.ClanView>,
  Fits<G.EditClanResponse, T.ClanView>,
  Fits<G.SetClanStatusResponse, T.ClanView>,
  Fits<G.AddClanNoteResponse, T.ClanNoteView>,
  Fits<G.AddClanClashResponse, T.ClanClashView>,
  Fits<T.ClanInput, G.ClanInput>,
  Fits<T.ClanEdit, G.ClanEdit>,
  Fits<T.ClanStatusInput, G.ClanStatusInput>,
  Fits<T.ClanNoteInput, G.ClanNoteInput>,
  Fits<T.ClanClashInput, G.ClanClashInput>,
]
