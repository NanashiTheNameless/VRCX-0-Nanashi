import type { useSortable } from '@dnd-kit/sortable';
import {
    ArrowUpToLineIcon,
    MoreHorizontalIcon,
    RssIcon,
    SettingsIcon,
    Trash2Icon
} from 'lucide-react';
import {
    type KeyboardEvent,
    type PointerEvent,
    useEffect,
    useCallback,
    useMemo,
    useRef,
    useState
} from 'react';
import { useTranslation } from 'react-i18next';

import { getFeedRowId } from '@/components/feed/feedRows';
import type {
    FeedFriendActions,
    FeedLocationActionPayload
} from '@/components/feed/feedTypes';
import { EmptyState } from '@/components/layout/PageScaffold';
import { useVirtualSidebarRows } from '@/components/sidebar/useVirtualSidebarRows';
import { cn } from '@/lib/utils';
import { FEED_FILTER_TYPES } from '@/repositories/feedRepository';
import type { FeedTimeDisplayModePreference } from '@/state/preferencesStore';
import { HintTooltip } from '@/ui/hint-tooltip';
import { Button } from '@/ui/shadcn/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuTrigger
} from '@/ui/shadcn/dropdown-menu';
import { Spinner } from '@/ui/shadcn/spinner';

import type { FeedColumnDensityConfig } from '../feedColumnsDensity';
import {
    clampFeedColumnWidth,
    type FeedColumnConfig,
    MAX_FEED_COLUMN_WIDTH,
    MIN_FEED_COLUMN_WIDTH
} from '../feedColumnsState';
import { useFeedNewTopRowKeys } from '../useFeedNewTopRowKeys';
import { FeedColumnItem } from './FeedColumnItem';
import { useFeedColumnRows } from './useFeedColumnRows';

type FeedColumnPaneProps = {
    actions: FeedFriendActions;
    column: FeedColumnConfig;
    densityConfig: FeedColumnDensityConfig;
    dragHandleProps?: {
        attributes?: ReturnType<typeof useSortable>['attributes'];
        listeners?: NonNullable<ReturnType<typeof useSortable>['listeners']>;
    };
    loadingPreviousInstancesKey: string;
    onDelete(columnId: string): void;
    onEdit(columnId: string): void;
    onOpenPreviousInstances(payload?: FeedLocationActionPayload): void;
    onResize(columnId: string, width: number): void;
    timeDisplayMode: FeedTimeDisplayModePreference;
};

type ColumnResizeSession = {
    pointerId: number;
    startX: number;
    startWidth: number;
};

function useColumnResize(width: number, onCommit: (width: number) => void) {
    const sessionRef = useRef<ColumnResizeSession | null>(null);
    const [draftWidth, setDraftWidth] = useState<number | null>(null);

    const start = (event: PointerEvent<HTMLElement>) => {
        event.preventDefault();
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        sessionRef.current = {
            pointerId: event.pointerId,
            startX: event.clientX,
            startWidth: width
        };
        setDraftWidth(width);
    };

    const move = (event: PointerEvent<HTMLElement>) => {
        const session = sessionRef.current;
        if (!session || session.pointerId !== event.pointerId) {
            return;
        }
        setDraftWidth(
            clampFeedColumnWidth(
                session.startWidth + event.clientX - session.startX
            )
        );
    };

    const end = (event: PointerEvent<HTMLElement>) => {
        const session = sessionRef.current;
        if (!session || session.pointerId !== event.pointerId) {
            return;
        }
        sessionRef.current = null;
        event.currentTarget.releasePointerCapture(event.pointerId);
        const nextWidth = clampFeedColumnWidth(
            session.startWidth + event.clientX - session.startX
        );
        setDraftWidth(null);
        if (nextWidth !== width) {
            onCommit(nextWidth);
        }
    };

    const keyDown = (event: KeyboardEvent<HTMLElement>) => {
        if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') {
            return;
        }
        event.preventDefault();
        const step = event.shiftKey ? 32 : 16;
        const nextWidth = clampFeedColumnWidth(
            width + (event.key === 'ArrowRight' ? step : -step)
        );
        if (nextWidth !== width) {
            onCommit(nextWidth);
        }
    };

    return {
        handlers: {
            onKeyDown: keyDown,
            onPointerCancel: end,
            onPointerDown: start,
            onPointerMove: move,
            onPointerUp: end
        },
        resizing: draftWidth !== null,
        width: draftWidth ?? width
    };
}

export function FeedColumnPane({
    actions,
    column,
    densityConfig,
    dragHandleProps,
    loadingPreviousInstancesKey,
    onDelete,
    onEdit,
    onOpenPreviousInstances,
    onResize,
    timeDisplayMode
}: FeedColumnPaneProps) {
    const { t } = useTranslation();
    const resize = useColumnResize(column.width, (width) =>
        onResize(column.id, width)
    );
    const { hasMore, loadOlder, loadingOlder, loadStatus, rows } =
        useFeedColumnRows(column);
    const resetKey = useMemo(
        () =>
            JSON.stringify({
                feedTypes: column.feedTypes,
                friendScope: column.friendScope,
                id: column.id
            }),
        [column.feedTypes, column.friendScope, column.id]
    );
    const newRowKeys = useFeedNewTopRowKeys(rows, resetKey);
    const rowHeight = densityConfig.rowHeight;
    const keyedRows = useMemo(
        () => rows.map((row) => ({ key: getFeedRowId(row), row })),
        [rows]
    );
    const estimateSize = useCallback(() => rowHeight, [rowHeight]);
    const { scrollToStart, scrollTop, totalSize, viewportRef, virtualItems } =
        useVirtualSidebarRows(keyedRows, estimateSize, {
            preserveScrollAnchor: true,
            anchorThreshold: rowHeight,
            resetKey
        });
    const [viewportElement, setViewportElement] =
        useState<HTMLDivElement | null>(null);
    const setViewportRef = useCallback(
        (element: HTMLDivElement | null) => {
            setViewportElement(element);
            viewportRef(element);
        },
        [viewportRef]
    );
    const sentinelRef = useRef<HTMLDivElement | null>(null);
    const atTop = scrollTop <= rowHeight;
    const [seenTopKey, setSeenTopKey] = useState('');
    const topKey = keyedRows[0]?.key ?? '';

    useEffect(() => {
        if (atTop) {
            setSeenTopKey(topKey);
        }
    }, [atTop, topKey]);

    const newCount = atTop
        ? 0
        : Math.max(
              0,
              keyedRows.findIndex((item) => item.key === seenTopKey)
          );

    useEffect(() => {
        const sentinel = sentinelRef.current;
        if (
            !hasMore ||
            loadingOlder ||
            !viewportElement ||
            !sentinel ||
            typeof IntersectionObserver !== 'function'
        ) {
            return;
        }
        const observer = new IntersectionObserver(
            (entries) => {
                if (entries.some((entry) => entry.isIntersecting)) {
                    loadOlder();
                }
            },
            { root: viewportElement, rootMargin: `${rowHeight * 8}px` }
        );
        observer.observe(sentinel);
        return () => observer.disconnect();
    }, [
        hasMore,
        loadOlder,
        loadingOlder,
        rowHeight,
        rows.length,
        viewportElement
    ]);

    const columnCoversAllFeed =
        column.friendScope.kind === 'all' &&
        !column.friendScope.excludedFavoriteGroupKeys?.length &&
        FEED_FILTER_TYPES.every((type) => column.feedTypes.includes(type));
    const showTypeHint = column.feedTypes.length > 1;

    return (
        <section
            className="border-border/60 bg-background/35 group/feed-column relative flex h-full min-h-0 shrink-0 flex-col overflow-hidden rounded-md border"
            style={{ width: resize.width }}
        >
            <div className="flex shrink-0 items-center gap-1 border-b py-1 pr-1 pl-3">
                <div
                    className="text-foreground min-w-0 flex-1 cursor-grab truncate text-sm leading-7 font-semibold"
                    {...dragHandleProps?.attributes}
                    {...dragHandleProps?.listeners}
                    aria-label={t('nav_menu.custom_nav.dynamic.drag_value', {
                        value: column.title
                    })}
                >
                    {column.title}
                </div>
                <DropdownMenu>
                    <HintTooltip label={t('accessibility.more')}>
                        <DropdownMenuTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="icon-sm"
                                    className="text-muted-foreground hover:text-foreground"
                                >
                                    <MoreHorizontalIcon data-icon="icon" />
                                </Button>
                            }
                        />
                    </HintTooltip>
                    <DropdownMenuContent align="end">
                        <DropdownMenuGroup>
                            <DropdownMenuItem onClick={() => onEdit(column.id)}>
                                <SettingsIcon data-icon="inline-start" />
                                {t('common.actions.configure')}
                            </DropdownMenuItem>
                            <DropdownMenuItem
                                variant="destructive"
                                onClick={() => onDelete(column.id)}
                            >
                                <Trash2Icon data-icon="inline-start" />
                                {t('common.actions.delete')}
                            </DropdownMenuItem>
                        </DropdownMenuGroup>
                    </DropdownMenuContent>
                </DropdownMenu>
            </div>
            <div className="relative min-h-0 flex-1">
                {atTop ? null : (
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        className="bg-popover absolute top-2 left-1/2 z-20 h-7 -translate-x-1/2 rounded-full border px-3 text-xs shadow-md"
                        onClick={scrollToStart}
                    >
                        <ArrowUpToLineIcon data-icon="inline-start" />
                        {newCount > 0
                            ? t('table.label.new_items_count', {
                                  count: newCount
                              })
                            : t('view.feed.columns.latest')}
                    </Button>
                )}
                <div
                    ref={setViewportRef}
                    className={cn(
                        'h-full min-h-0 overflow-y-auto [overflow-anchor:none]',
                        loadStatus === 'error' && 'text-destructive'
                    )}
                >
                    {loadStatus === 'running' ? (
                        <div className="text-muted-foreground flex h-full items-center justify-center gap-2 text-sm">
                            <Spinner />
                            {t('view.feed.loading.loading_feed_rows')}
                        </div>
                    ) : rows.length ? (
                        <>
                            <div
                                className="relative"
                                style={{ height: totalSize }}
                            >
                                {virtualItems.map(({ key, row, start }) => (
                                    <div
                                        key={key}
                                        className="absolute right-0 left-0"
                                        style={{
                                            transform: `translateY(${start}px)`
                                        }}
                                    >
                                        <FeedColumnItem
                                            actions={actions}
                                            animateEntry={newRowKeys.has(
                                                String(key)
                                            )}
                                            densityConfig={densityConfig}
                                            loadingPreviousInstancesKey={
                                                loadingPreviousInstancesKey
                                            }
                                            onOpenPreviousInstances={
                                                onOpenPreviousInstances
                                            }
                                            row={row.row}
                                            showTypeHint={showTypeHint}
                                            timeDisplayMode={timeDisplayMode}
                                        />
                                    </div>
                                ))}
                            </div>
                            <div
                                ref={sentinelRef}
                                className="text-muted-foreground flex min-h-2 justify-center py-1"
                            >
                                {loadingOlder ? <Spinner /> : null}
                            </div>
                        </>
                    ) : loadStatus === 'error' ? (
                        <div className="text-muted-foreground flex h-full items-center justify-center px-4 text-center text-sm">
                            {t('view.feed.error.feed_query_failed')}
                        </div>
                    ) : columnCoversAllFeed ? (
                        <EmptyState
                            variant="panel"
                            className="h-full"
                            icon={RssIcon}
                            title={t('empty_state.feed_title')}
                            description={t('empty_state.feed_description')}
                        />
                    ) : (
                        <EmptyState
                            variant="panel"
                            className="h-full"
                            title={t('view.feed.columns.empty_title')}
                            description={t(
                                'view.feed.columns.empty_description'
                            )}
                        >
                            <Button
                                type="button"
                                variant="link"
                                onClick={() => onEdit(column.id)}
                            >
                                {t('common.actions.configure')}
                            </Button>
                        </EmptyState>
                    )}
                </div>
            </div>
            <div
                role="slider"
                tabIndex={0}
                aria-label={t('accessibility.resize_column', {
                    column: column.title
                })}
                aria-orientation="horizontal"
                aria-valuemin={MIN_FEED_COLUMN_WIDTH}
                aria-valuemax={MAX_FEED_COLUMN_WIDTH}
                aria-valuenow={resize.width}
                aria-valuetext={`${resize.width} pixels`}
                data-resizing={resize.resizing ? '' : undefined}
                className="absolute top-0 right-0 z-30 h-full w-1.5 cursor-col-resize touch-none outline-none after:absolute after:inset-y-1.5 after:left-1/2 after:w-0.5 after:-translate-x-1/2 after:rounded-full after:content-[''] hover:after:bg-(--vrcx-0-resize-accent) focus-visible:after:bg-(--vrcx-0-resize-accent) data-[resizing]:after:bg-(--vrcx-0-resize-accent-active)"
                {...resize.handlers}
            />
        </section>
    );
}
