export default class Conrec {
    constructor(
        drawContour: (startX: number, startY: number, endX: number, endY: number, level: number, index: number) => void,
    );
    contour(
        data: number[][],
        ilb: number,
        iub: number,
        jlb: number,
        jub: number,
        x: number[],
        y: number[],
        levels: number,
        values: number[],
    ): void;
}
