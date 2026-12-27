/** The end of every bar of the base quota, in tenths of a percentage point. It's the same for everyone. */
const END = 1500;

const position = (share: number) => (Math.min(Math.max(share, 0), END) / END) * 100;

/** How much of the bar a share fills, from 0 to 100. The number next to it shows values beyond both ends. */
export const quotaFill = position;

/** Where the line of 100% of the base quota is, from 0 to 100. */
export const QUOTA_LINE = position(1000);
