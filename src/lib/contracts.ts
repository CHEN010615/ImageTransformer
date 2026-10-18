export type ImageFormat = "jpeg" | "png" | "bmp";
export type SourceKind = "file" | "directory" | "zip";
export interface RuleSet { minBytes:number|null; maxBytes:number|null; geometry:{mode:"ratio"|"exact";width:number;height:number}; allowedFormats:ImageFormat[] }
export interface SavedRule {id:string;name:string;revision:number;createdAt:string;updatedAt:string;rule:RuleSet}
export interface RuleStore {schemaVersion:1;storeRevision:number;rules:SavedRule[]}
export interface SourceRef {sourceId:string;kind:SourceKind;displayPath:string;displayName:string}
export interface Problem {code:string;message:string;details:Record<string,unknown>}
export interface ApiError {code:string;message:string;recovery:string;fieldErrors:{field:string;code:string;message:string}[]}
export type Location = {kind:"file";displayPath:string;relativePath:string|null}|{kind:"zip_entry";archivePath:string;entryPath:string;entryIndex:number};
export interface ImageInfo {bytes:number|null;actualFormat:ImageFormat|null;extension:string|null;rawWidth:number|null;rawHeight:number|null;width:number|null;height:number|null;orientation:number|null;hasAlpha:boolean|null}
export type ProcessingStatus="not_started"|"not_needed"|"not_applicable"|"queued"|"running"|"awaiting_commit"|"succeeded"|"unachievable"|"failed"|"skipped"|"cancelled"|"partial";
export interface ImageRecord {
 itemId:string;ordinal:number;location:Location;original:ImageInfo;
 inspection:{status:"passed"|"noncompliant"|"unreadable";failures:Problem[];warnings:Problem[]};
 processing:{status:ProcessingStatus;stage:string|null;targetFormat:ImageFormat|null;output:{location:Location;info:ImageInfo}|null;originalDisposition:string;problem:Problem|null};
}
export interface SourceIssue {issueId:string;displayPath:string;severity:string;blocksProcessing:boolean;problem:Problem}
export interface ScanCounts {discovered:number;inspected:number;passed:number;noncompliant:number;unreadable:number;ignoredEntries:number;sourceIssues:number}
export interface ProcessingCounts {scope:number;queued:number;running:number;awaitingCommit:number;succeeded:number;unachievable:number;failed:number;skipped:number;cancelled:number;partial:number}
export interface JobSnapshot {
 jobId:string;source:SourceRef;ruleSnapshot:RuleSet;processingPolicyVersion:string;
 state:"scanning"|"ready"|"preparing"|"processing"|"cancelling"|"completed"|"cancelled"|"failed";phase:string;
 revision:number;resultsRevision:number;issuesRevision:number;lastEventSeq:number;scanComplete:boolean;scanCoverage:string;
 scan:ScanCounts;processing:ProcessingCounts|null;currentPlanId:string|null;cancelRequested:boolean;canCancel:boolean;canPrepare:boolean;canRelease:boolean;
 sourceCommit:string;terminalError:ApiError|null;createdAt:string;updatedAt:string;finishedAt:string|null;
}
export interface ProcessingPlan {
 planId:string|null;jobId:string;basedOnResultsRevision:number;processingPolicyVersion:string;createdAt:string;
 scopeCount:number;eligibleCount:number;skippedCount:number;skipReasons:{code:string;count:number}[];
 conversionCount:number;geometryChangeCount:number;whiteCompositeCount:number;defaultTargetFormat:ImageFormat;
 outputFormatCounts:{format:ImageFormat;count:number}[];warnings:string[];blockingProblems:Problem[];
}
export interface JobEvent {jobId:string;seq:number;kind:string;snapshot:JobSnapshot}
export interface ResultQuery {offset:number;limit:number;inspection:"all"|"passed"|"noncompliant"|"unreadable";processing:ProcessingStatus|"all";search:string;expectedRevision:number|null}
export interface ResultPage {jobId:string;revision:number;offset:number;limit:number;total:number;items:ImageRecord[]}
export interface IssuePage {jobId:string;revision:number;offset:number;limit:number;total:number;items:SourceIssue[]}
export type SaveRequest = {mode:"create";expectedStoreRevision:number;name:string;rule:RuleSet}|{mode:"update";ruleId:string;expectedRevision:number;expectedStoreRevision:number;name:string;rule:RuleSet};
